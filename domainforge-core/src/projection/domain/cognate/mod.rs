//! Cognate application renderer. A policy is enforced by the generated app, or the
//! projection fails and writes nothing. Conventions: `CONVENTIONS.md`.

mod contract;

use self::contract::Contract;
use crate::graph::Graph;
use crate::parser::{Rule, SeaParser};
use crate::policy::{BinaryOp, Expression, Policy, PolicyModality, Quantifier};
use crate::projection::sink::ArtifactSink;
use indexmap::{IndexMap, IndexSet};
use pest::Parser;
use rust_decimal::Decimal;
use std::collections::BTreeSet;
use std::str::FromStr;

const APP: &str = include_str!("app.ts");
const DECIMAL: &str = include_str!("decimal.ts");
const CONVENTIONS: &str = include_str!("CONVENTIONS.md");

/// The pinned Cognate release the generated app is written against.
const COGNATE_VERSION: &str = "0.32.1";

struct Limit {
    policy: String,
    limit: String,
    inclusive: bool,
    approval: bool,
}

struct FlowModel {
    resource: crate::ConceptId,
    capability: String,
    semantic_id: String,
    unit: String,
    approvers: IndexSet<String>,
    rules: Vec<Limit>,
}

/// `source` is the model text the graph was built from; the app loads it at run time.
pub fn emit(graph: &Graph, source: &str, sink: &mut ArtifactSink) -> Result<Vec<String>, String> {
    let ast = crate::parser::parse(source).map_err(|e| format!("model does not parse: {e}"))?;
    if !ast.metadata.imports.is_empty() {
        return Err("models with imports are not supported: the app loads one file".to_string());
    }
    check_policy_literals(source)?;
    let typed = contract::load(&ast, source)?;
    // The contract's own resolution shares concept identity with its operations.
    let graph = typed.as_ref().map_or(graph, |t| &t.graph);
    if typed.is_none() {
        check_namespaces(graph, source)?;
    }
    let model = model_ts(graph, typed.as_ref())?;
    let host = host_ts(&model);
    let generated = [
        ("src/generated/model.sea", source.to_string()),
        ("src/generated/model.ts", model.text),
        ("src/generated/app.ts", APP.to_string()),
        ("src/generated/decimal.ts", DECIMAL.to_string()),
        ("src/generated/CONVENTIONS.md", CONVENTIONS.to_string()),
    ];
    let owned = [
        ("src/host.ts", host),
        ("package.json", package_json()),
        ("tsconfig.json", TSCONFIG.to_string()),
    ];
    sink.write_together(&generated)?;
    let mut written: Vec<String> = generated.iter().map(|(rel, _)| rel.to_string()).collect();
    for (rel, text) in &owned {
        if !sink.exists(rel) {
            sink.write(rel, text)?;
            written.push(rel.to_string());
        }
    }
    Ok(written)
}

/// The parser holds a number in a policy as `f64`. Refuse one that would change on the way,
/// before it can become a limit.
fn check_policy_literals(source: &str) -> Result<(), String> {
    let pairs = SeaParser::parse(Rule::program, source).map_err(|e| e.to_string())?;
    for policy in pairs.flatten().filter(|p| p.as_rule() == Rule::policy_decl) {
        for number in policy
            .into_inner()
            .flatten()
            .filter(|p| p.as_rule() == Rule::number)
        {
            let written = number.as_str();
            let held = written
                .parse::<f64>()
                .ok()
                .and_then(|n| Decimal::from_str(&n.to_string()).ok());
            // `from_str` would round a literal of more than 28 places, and so agree with `held`.
            if held.is_none() || held != Decimal::from_str_exact(written).ok() {
                return Err(format!(
                    "policy literal {written} cannot be held exactly; write it with fewer digits"
                ));
            }
        }
    }
    Ok(())
}

/// The app loads `model.sea` alone, so the ids bound here must be the ones that file yields,
/// not ones a namespace registry or the command line supplied.
fn check_namespaces(graph: &Graph, source: &str) -> Result<(), String> {
    let alone = crate::parser::parse_to_graph(source).map_err(|e| e.to_string())?;
    let namespaces = |g: &Graph| -> BTreeSet<String> {
        let entities = g.all_entities();
        let flows = g.all_flows();
        entities
            .iter()
            .map(|e| format!("{}::{}", e.namespace(), e.name()))
            .chain(flows.iter().map(|f| f.namespace().to_string()))
            .collect()
    };
    if namespaces(graph) != namespaces(&alone) {
        return Err(
            "the model's namespace comes from outside the file: add @namespace to it".to_string(),
        );
    }
    Ok(())
}

struct Model {
    text: String,
    entities: Vec<String>,
    flows: Vec<String>,
    operations: Vec<String>,
}

fn model_ts(graph: &Graph, typed: Option<&Contract>) -> Result<Model, String> {
    let mut used = IndexSet::new();
    let mut claim = |capability: String| {
        if used.insert(capability.clone()) {
            Ok(capability)
        } else {
            Err(format!(
                "two declarations yield the same capability '{capability}'"
            ))
        }
    };

    let mut type_names = IndexSet::new();
    let mut types = match typed {
        Some(typed) => typed.types(&mut type_names)?,
        None => String::new(),
    };
    let mut handlers = String::new();
    let mut entities = String::new();
    let mut entity_ids = Vec::new();
    for entity in graph.all_entities() {
        let capability = claim(format!("entity.{}.lookup", slug(entity.name())?))?;
        let name = format!("{}Entity", pascal(entity.name())?);
        if !type_names.insert(name.clone()) {
            return Err(format!("two declarations yield the same type '{name}'"));
        }
        let (interface, shape) = match typed {
            Some(typed) => typed.entity(entity.name(), &name)?,
            None => None,
        }
        .unwrap_or_else(|| {
            (
                format!("export interface {name} {{\n  readonly id: string;\n}}\n\n"),
                "null".to_string(),
            )
        });
        types.push_str(&interface);
        handlers.push_str(&format!(
            "  readonly {}: (key: string) => {name} | null | Promise<{name} | null>;\n",
            quote(&capability)
        ));
        entities.push_str(&format!(
            "  {{ capability: {}, semanticId: {}, shape: {shape} }},\n",
            quote(&capability),
            quote(&format!("{}::{}", entity.namespace(), entity.name()))
        ));
        entity_ids.push(capability);
    }

    let mut flows: IndexMap<crate::ConceptId, FlowModel> = IndexMap::new();
    for flow in graph.all_flows() {
        let resource = graph
            .get_resource(flow.resource_id())
            .ok_or("a flow names an unknown resource")?;
        let from = graph
            .get_entity(flow.from_id())
            .ok_or("a flow names an unknown entity")?;
        let to = graph
            .get_entity(flow.to_id())
            .ok_or("a flow names an unknown entity")?;
        let semantic_id = format!(
            "{}::flow({}::{}|{}::{}|{}::{})",
            flow.namespace(),
            resource.namespace(),
            resource.name(),
            from.namespace(),
            from.name(),
            to.namespace(),
            to.name()
        );
        if flows.values().any(|f| f.semantic_id == semantic_id) {
            return Err(format!("more than one flow is '{semantic_id}'"));
        }
        let capability = claim(format!(
            "flow.{}.{}.{}",
            slug(resource.name())?,
            slug(from.name())?,
            slug(to.name())?
        ))?;
        flows.insert(
            flow.id().clone(),
            FlowModel {
                resource: flow.resource_id().clone(),
                capability,
                semantic_id,
                unit: resource.unit_symbol().to_string(),
                approvers: IndexSet::new(),
                rules: Vec::new(),
            },
        );
    }

    // `via: flow "Money"` names the resource that flows, so it covers every flow of it.
    let mut approvals: IndexMap<crate::ConceptId, String> = IndexMap::new();
    for relation in graph.all_relations() {
        if relation.predicate() != "approves" {
            continue;
        }
        let resource = relation.via_flow().ok_or_else(|| {
            format!(
                "relation '{}' approves nothing: name the flow with `via: flow`",
                relation.name()
            )
        })?;
        let role = graph
            .get_role(relation.subject_role())
            .ok_or("an approval relation names an unknown role")?;
        let mut covered = false;
        for (id, flow) in flows.iter_mut().filter(|(_, f)| f.resource == *resource) {
            covered = true;
            flow.approvers.insert(role.name().to_string());
            approvals.insert(id.clone(), relation.name().to_string());
        }
        if !covered {
            return Err(format!(
                "relation '{}' approves a flow the model does not declare",
                relation.name()
            ));
        }
    }

    // Graph iteration order of policies is the declaration order.
    let bound = typed.map(Contract::bound_policies).unwrap_or_default();
    for policy in graph
        .all_policies()
        .into_iter()
        .filter(|p| !bound.contains(&p.id))
    {
        let (limit, inclusive, approval) =
            compile(policy).map_err(|why| format!("policy '{}': {why}", policy.name))?;
        for flow in flows.values_mut() {
            if approval && flow.approvers.is_empty() {
                return Err(format!(
                    "policy '{}': flow '{}' has no 'approves' relation via it",
                    policy.name, flow.semantic_id
                ));
            }
            flow.rules.push(Limit {
                policy: policy.name.clone(),
                limit: limit.clone(),
                inclusive,
                approval,
            });
        }
    }
    for (id, relation) in approvals {
        let flow = &mut flows[&id];
        if !flow.rules.iter().any(|rule| rule.approval) {
            flow.rules.push(Limit {
                policy: relation,
                limit: "0".to_string(),
                inclusive: true,
                approval: true,
            });
        }
    }

    let mut flow_rows = String::new();
    let mut flow_ids = Vec::new();
    for flow in flows.values() {
        let rules: Vec<String> = flow
            .rules
            .iter()
            .map(|r| {
                format!(
                    "{{ policy: {}, limit: {}, inclusive: {}, otherwise: {} }}",
                    quote(&r.policy),
                    r.limit,
                    r.inclusive,
                    quote(if r.approval { "approval" } else { "refuse" })
                )
            })
            .collect();
        let approvers: Vec<String> = flow.approvers.iter().map(|a| quote(a)).collect();
        handlers.push_str(&format!(
            "  readonly {}: (request: FlowRequest, context: HandlerContext) => Json | Promise<Json>;\n",
            quote(&flow.capability)
        ));
        flow_rows.push_str(&format!(
            "  {{\n    capability: {}, agentId: {},\n    semanticId: {},\n    unit: {},\n    approvers: [{}],\n    rules: [{}],\n  }},\n",
            quote(&flow.capability),
            quote(&format!("agent.{}", flow.capability)),
            quote(&flow.semantic_id),
            quote(&flow.unit),
            approvers.join(", "),
            rules.join(", "),
        ));
        flow_ids.push(flow.capability.clone());
    }

    let mut operation_rows = String::new();
    let mut operation_ids = Vec::new();
    for operation in typed.iter().flat_map(|t| &t.contract.operations) {
        let typed = typed.ok_or("operations need a contract")?;
        let (capability, handler, row) = typed.operation(operation)?;
        operation_ids.push(claim(capability)?);
        handlers.push_str(&handler);
        operation_rows.push_str(&row);
    }

    let text = format!(
        r#"// Generated by DomainForge (domain-cognate). Overwritten on regeneration.
import type {{ HandlerContext, Json }} from "@godspeedai/cognate-kernel-api";

export interface FlowRequest {{
  readonly quantity: number;
  readonly unit: string;
  readonly from: string;
  readonly to: string;
}}

export interface Rule {{
  readonly policy: string;
  readonly limit: number;
  readonly inclusive: boolean;
  readonly otherwise: "approval" | "refuse";
}}

export interface Flow {{
  readonly capability: string;
  readonly agentId: string;
  readonly semanticId: string;
  readonly unit: string;
  readonly approvers: readonly string[];
  readonly rules: readonly Rule[];
}}

export type Type =
  | "string" | "int" | "decimal" | "bool" | "timestamp" | "uuid"
  | {{ readonly oneOf: readonly string[] }}
  | {{ readonly listOf: Type }};

export interface Field {{
  readonly type: Type;
  readonly optional: boolean;
  readonly min?: string;
  readonly max?: string;
  readonly above?: string;
  readonly below?: string;
  readonly minLength?: number;
  readonly maxLength?: number;
  readonly minItems?: number;
  readonly maxItems?: number;
}}

export type Shape = Readonly<Record<string, Field>>;

export interface Precondition {{
  readonly policy: string;
  readonly code: string;
  readonly holds: (input: Readonly<Record<string, any>>) => boolean;
}}

export interface Operation {{
  readonly capability: string;
  readonly semanticId: string;
  readonly role: string | null;
  readonly invalidCode: string;
  readonly input: Shape;
  readonly output: Shape;
  readonly preconditions: readonly Precondition[];
  /** What the app cannot enforce; `src/host.ts` must record it verbatim. */
  readonly guarantee: string;
}}

{types}export interface Handlers {{
{handlers}}}

export const ENTITIES: readonly {{ readonly capability: string; readonly semanticId: string; readonly shape: Shape | null }}[] = [
{entities}];

export const FLOWS: readonly Flow[] = [
{flow_rows}];

export const OPERATIONS: readonly Operation[] = [
{operation_rows}];

export const CAPABILITY_IDS: readonly string[] = [...ENTITIES, ...FLOWS, ...OPERATIONS].map((c) => c.capability);
"#
    );
    // Only the generated comparisons need the import.
    let text = if text.contains("compareDecimal(i[") {
        format!("import {{ compareDecimal }} from \"./decimal.ts\";\n{text}")
    } else {
        text
    };
    Ok(Model {
        text,
        entities: entity_ids,
        flows: flow_ids,
        operations: operation_ids,
    })
}

/// `(limit, inclusive, approval allowed above it)`, or why the policy cannot be enforced.
fn compile(policy: &Policy) -> Result<(String, bool, bool), String> {
    const FORMS: &str = "only `forall f in flows: (f.quantity <= N)` (or `<`), optionally \
`or exists r in relations: (r.predicate = \"approves\")`, can be enforced";
    match policy.modality {
        PolicyModality::Obligation => {}
        PolicyModality::Permission => {
            return Err("a Permission policy grants, and the app grants nothing".to_string())
        }
        // Its expression must not hold; compiled like an Obligation it would allow what it forbids.
        PolicyModality::Prohibition => {
            return Err("a Prohibition cannot be enforced; write it as an Obligation".to_string())
        }
    }
    let Expression::Quantifier {
        quantifier: Quantifier::ForAll,
        variable,
        collection,
        condition,
    } = policy.expression()
    else {
        return Err(FORMS.to_string());
    };
    if !is_name(collection, "flows") {
        return Err(FORMS.to_string());
    }
    let (comparison, approval) = match condition.as_ref() {
        Expression::Binary {
            op: BinaryOp::Or,
            left,
            right,
        } => {
            if !is_approval_exists(right) {
                return Err(FORMS.to_string());
            }
            (left.as_ref(), true)
        }
        other => (other, false),
    };
    let Expression::Binary { op, left, right } = comparison else {
        return Err(FORMS.to_string());
    };
    let inclusive = match op {
        BinaryOp::LessThanOrEqual => true,
        BinaryOp::LessThan => false,
        _ => return Err(FORMS.to_string()),
    };
    let Expression::Literal(serde_json::Value::Number(number)) = right.as_ref() else {
        return Err(FORMS.to_string());
    };
    if !is_member(left, variable, "quantity") {
        return Err(FORMS.to_string());
    }
    // The app compares doubles; past this bound neighbouring integers collapse.
    let limit = number
        .as_f64()
        .filter(|n| n.abs() <= 9_007_199_254_740_991.0)
        .ok_or_else(|| format!("limit {number} is not exact in TypeScript"))?;
    Ok((limit.to_string(), inclusive, approval))
}

fn is_approval_exists(expr: &Expression) -> bool {
    let Expression::Quantifier {
        quantifier: Quantifier::Exists,
        variable,
        collection,
        condition,
    } = expr
    else {
        return false;
    };
    is_name(collection, "relations")
        && matches!(
            condition.as_ref(),
            Expression::Binary { op: BinaryOp::Equal, left, right }
                if is_member(left, variable, "predicate")
                    && matches!(right.as_ref(), Expression::Literal(v) if v == "approves")
        )
}

fn is_name(expr: &Expression, name: &str) -> bool {
    matches!(expr, Expression::Variable(v) if v == name)
}

fn is_member(expr: &Expression, object_name: &str, member_name: &str) -> bool {
    match expr {
        Expression::MemberAccess { object, member } => {
            object == object_name && member == member_name
        }
        Expression::Variable(name) => *name == format!("{object_name}.{member_name}"),
        _ => false,
    }
}

fn quote(text: &str) -> String {
    serde_json::Value::String(text.to_string()).to_string()
}

fn words(name: &str) -> impl Iterator<Item = &str> {
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
}

fn slug(name: &str) -> Result<String, String> {
    let slug = words(name)
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>()
        .join("_");
    if slug.is_empty() {
        Err(format!(
            "'{name}' has no ASCII letters or digits to name it"
        ))
    } else {
        Ok(slug)
    }
}

fn pascal(name: &str) -> Result<String, String> {
    let pascal: String = words(name)
        .map(|word| {
            let (first, rest) = word.split_at(1);
            format!("{}{rest}", first.to_ascii_uppercase())
        })
        .collect();
    if pascal.starts_with(|c: char| c.is_ascii_alphabetic()) {
        Ok(pascal)
    } else {
        Err(format!("'{name}' cannot name a TypeScript type"))
    }
}

fn host_ts(model: &Model) -> String {
    let stubs: String = model
        .entities
        .iter()
        .chain(&model.flows)
        .chain(&model.operations)
        .map(|capability| {
            format!(
                "  {key}: () => {{\n    throw new Error({message});\n  }},\n",
                key = quote(capability),
                message = quote(&format!("{capability} is not implemented")),
            )
        })
        .collect();
    let (declarations, options) = if model.operations.is_empty() {
        ("", "")
    } else {
        (
            r#"
// Who holds a role an operation names. Nobody, until you say so.
export const hasRole = (_context: HandlerContext, _role: string): boolean => false;
// The app cannot enforce storage guarantees. Once a handler does, copy its operation's
// `guarantee` text from ./generated/model.ts here; the app will not start without it.
export const guarantees: Readonly<Record<string, string>> = {};
"#,
            ", hasRole, guarantees",
        )
    };
    let context_import = if model.operations.is_empty() {
        ""
    } else {
        "import type { HandlerContext } from \"@godspeedai/cognate-kernel-api\";\n"
    };
    format!(
        r#"// Yours: written once and never overwritten.
import {{ denyAll }} from "@godspeedai/cognate-kernel-api";
{context_import}import type {{ ActionPolicy, RuntimeStoreConfig }} from "@godspeedai/cognate-runtime-bun";
import {{ createApp }} from "./generated/app.ts";
import type {{ Handlers }} from "./generated/model.ts";

export const handlers: Handlers = {{
{stubs}}};

// Nothing is allowed until you say who may do it.
export const policy = denyAll;
export const actions: ActionPolicy = {{
  authorize: () => ({{ allow: false, reason: "no authorization is configured in src/host.ts" }}),
}};
{declarations}
export const start = (store: RuntimeStoreConfig) => createApp({{ store, handlers, policy, actions{options} }});
"#
    )
}

fn package_json() -> String {
    let dependencies: Vec<String> = [
        "client",
        "domainforge",
        "kernel-api",
        "projections",
        "runtime-api",
        "runtime-bun",
    ]
    .iter()
    .map(|name| format!("    \"@godspeedai/cognate-{name}\": \"{COGNATE_VERSION}\""))
    .collect();
    format!(
        r#"{{
  "name": "cognate-app",
  "version": "0.1.0",
  "private": true,
  "type": "module",
  "scripts": {{ "test": "bun test", "typecheck": "tsc -p tsconfig.json" }},
  "dependencies": {{
{}
  }},
  "devDependencies": {{ "@types/bun": "1.3.4", "typescript": "5.9.3" }}
}}
"#,
        dependencies.join(",\n")
    )
}

const TSCONFIG: &str = r#"{
  "compilerOptions": {
    "target": "ESNext",
    "module": "ESNext",
    "moduleResolution": "bundler",
    "strict": true,
    "noEmit": true,
    "skipLibCheck": true,
    "allowImportingTsExtensions": true,
    "types": ["bun"]
  },
  "include": ["src"]
}
"#;
