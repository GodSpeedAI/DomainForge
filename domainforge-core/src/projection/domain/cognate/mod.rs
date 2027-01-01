//! Cognate application renderer. A policy is enforced by the generated app, or the
//! projection fails and writes nothing. Conventions: `CONVENTIONS.md`.

use crate::application::{FieldContract, FieldType, ScalarType};
use crate::graph::Graph;
use crate::parser::ast::AstNode;
use crate::policy::{BinaryOp, Expression, Policy, PolicyModality, Quantifier};
use crate::projection::sink::ArtifactSink;
use indexmap::{IndexMap, IndexSet};

const APP: &str = include_str!("app.ts");
const CONVENTIONS: &str = include_str!("CONVENTIONS.md");

/// The pinned Cognate release the generated app is written against.
const COGNATE_VERSION: &str = "0.8.0";

struct Rule {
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
    rules: Vec<Rule>,
}

/// `source` is the model text the graph was built from; the app loads it at run time.
pub fn emit(graph: &Graph, source: &str, sink: &mut ArtifactSink) -> Result<Vec<String>, String> {
    check_source(source)?;
    let model = model_ts(graph)?;
    let generated = [
        ("src/generated/model.sea", source.to_string()),
        ("src/generated/model.ts", model.text),
        ("src/generated/app.ts", APP.to_string()),
        ("src/generated/CONVENTIONS.md", CONVENTIONS.to_string()),
    ];
    let owned = [
        ("src/host.ts", host_ts(&model.entities, &model.flows)),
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

fn check_source(source: &str) -> Result<(), String> {
    let ast = crate::parser::parse(source).map_err(|e| format!("model does not parse: {e}"))?;
    if !ast.metadata.imports.is_empty() {
        return Err("models with imports are not supported: the app loads one file".to_string());
    }
    for declaration in &ast.declarations {
        let node = match &declaration.node {
            AstNode::Export(inner) => &inner.node,
            node => node,
        };
        if let AstNode::Operation(operation) = node {
            return Err(format!(
                "operation '{}' is not supported yet: its contract would not be enforced",
                operation.name
            ));
        }
    }
    Ok(())
}

struct Model {
    text: String,
    entities: Vec<String>,
    flows: Vec<String>,
}

fn model_ts(graph: &Graph) -> Result<Model, String> {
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

    let mut types = String::new();
    let mut handlers = String::new();
    let mut entities = String::new();
    let mut entity_ids = Vec::new();
    for entity in graph.all_entities() {
        let capability = claim(format!("entity.{}.lookup", slug(entity.name())?))?;
        let name = format!("{}Entity", pascal(entity.name())?);
        if types.contains(&format!("interface {name} ")) {
            return Err(format!("two entities yield the same type '{name}'"));
        }
        let fields = match graph.entity_contract(entity.id()) {
            Some(contract) => contract
                .fields
                .iter()
                .map(|field| field_ts(graph, entity.name(), field))
                .collect::<Result<Vec<_>, _>>()?
                .concat(),
            None => "  readonly id: string;\n".to_string(),
        };
        types.push_str(&format!("export interface {name} {{\n{fields}}}\n\n"));
        handlers.push_str(&format!(
            "  readonly {}: (key: string) => {name} | null | Promise<{name} | null>;\n",
            quote(&capability)
        ));
        entities.push_str(&format!(
            "  {{ capability: {}, semanticId: {} }},\n",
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
    for policy in graph.all_policies() {
        let (limit, inclusive, approval) =
            compile(policy).map_err(|why| format!("policy '{}': {why}", policy.name))?;
        for flow in flows.values_mut() {
            if approval && flow.approvers.is_empty() {
                return Err(format!(
                    "policy '{}': flow '{}' has no 'approves' relation via it",
                    policy.name, flow.semantic_id
                ));
            }
            flow.rules.push(Rule {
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
            flow.rules.push(Rule {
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

{types}export interface Handlers {{
{handlers}}}

export const ENTITIES: readonly {{ readonly capability: string; readonly semanticId: string }}[] = [
{entities}];

export const FLOWS: readonly Flow[] = [
{flow_rows}];

export const CAPABILITY_IDS: readonly string[] = [...ENTITIES, ...FLOWS].map((c) => c.capability);
"#
    );
    Ok(Model {
        text,
        entities: entity_ids,
        flows: flow_ids,
    })
}

/// `(limit, inclusive, approval allowed above it)`, or why the policy cannot be enforced.
fn compile(policy: &Policy) -> Result<(String, bool, bool), String> {
    const FORMS: &str = "only `forall f in flows: (f.quantity <= N)` (or `<`), optionally \
`or exists r in relations: (r.predicate = \"approves\")`, can be enforced";
    if policy.modality == PolicyModality::Permission {
        return Err("a Permission policy grants, and the app grants nothing".to_string());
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

fn field_ts(graph: &Graph, entity: &str, field: &FieldContract) -> Result<String, String> {
    if !field.constraints.is_empty() || field.default.is_some() {
        return Err(format!(
            "entity '{entity}' field '{}' has constraints or a default that the app would not enforce",
            field.name
        ));
    }
    Ok(format!(
        "  readonly {}{}: {};\n",
        quote(&field.name),
        if field.optional { "?" } else { "" },
        type_ts(graph, &field.field_type)?
    ))
}

fn type_ts(graph: &Graph, field_type: &FieldType) -> Result<String, String> {
    Ok(match field_type {
        FieldType::Scalar { scalar } => match scalar {
            ScalarType::Int => "number",
            ScalarType::Bool => "boolean",
            // Decimals stay strings so no digits are lost.
            ScalarType::String | ScalarType::Decimal | ScalarType::Timestamp | ScalarType::Uuid => {
                "string"
            }
        }
        .to_string(),
        FieldType::Quantity { .. } => "string".to_string(),
        FieldType::EntityRef { .. } => "string".to_string(),
        FieldType::Enum { symbol } => graph
            .enum_contract(symbol)
            .ok_or_else(|| format!("unknown enum '{}'", symbol.0))?
            .members
            .iter()
            .map(|member| quote(&member.wire))
            .collect::<Vec<_>>()
            .join(" | "),
        FieldType::List { element } => format!("readonly ({})[]", type_ts(graph, element)?),
    })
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

fn host_ts(entities: &[String], flows: &[String]) -> String {
    let stubs: String = entities
        .iter()
        .chain(flows)
        .map(|capability| {
            format!(
                "  {key}: () => {{\n    throw new Error({message});\n  }},\n",
                key = quote(capability),
                message = quote(&format!("{capability} is not implemented")),
            )
        })
        .collect();
    format!(
        r#"// Yours: written once and never overwritten.
import {{ denyAll }} from "@godspeedai/cognate-kernel-api";
import type {{ ActionPolicy, RuntimeStoreConfig }} from "@godspeedai/cognate-runtime-bun";
import {{ createApp }} from "./generated/app.ts";
import type {{ Handlers }} from "./generated/model.ts";

export const handlers: Handlers = {{
{stubs}}};

// Nothing is allowed until you say who may do it.
export const policy = denyAll;
export const actions: ActionPolicy = {{
  authorize: () => ({{ allow: false, reason: "no authorization is configured in src/host.ts" }}),
}};

export const start = (store: RuntimeStoreConfig) => createApp({{ store, handlers, policy, actions }});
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
