//! The typed-contract half of the Cognate renderer: enums, records, entity fields and
//! operations, read from `ApplicationContractDocument`.

use super::{pascal, quote, slug};
use crate::application::{
    resolve_application_contract, resolve_application_graph, AccessMode, ActorRef,
    ApplicationContract, ConcurrencyStrategy, Direction, EffectKind, FailureKind, FieldConstraint,
    FieldContract, FieldType, IdempotencyStrategy, OperationContract, ScalarType,
    TransactionBoundary,
};
use crate::graph::Graph;
use crate::parser::ast::{Ast, AstNode};
use crate::policy::{BinaryOp, Expression, Policy, PolicyModality, UnaryOp};
use indexmap::IndexSet;

/// Names the generated `model.ts` or TypeScript already uses.
const RESERVED: [&str; 18] = [
    "FlowRequest",
    "Rule",
    "Flow",
    "Handlers",
    "Field",
    "Type",
    "Shape",
    "Precondition",
    "Operation",
    "HandlerContext",
    "Json",
    "Record",
    "Readonly",
    "String",
    "Number",
    "Boolean",
    "Promise",
    "Array",
];

pub(super) struct Contract {
    pub graph: Graph,
    pub contract: ApplicationContract,
}

/// The contract, when the model declares something only the contract types.
pub(super) fn load(ast: &Ast, source: &str) -> Result<Option<Contract>, String> {
    let typed = ast.declarations.iter().any(|declaration| {
        let node = match &declaration.node {
            AstNode::Export(inner) => &inner.node,
            node => node,
        };
        matches!(
            node,
            AstNode::Record(_)
                | AstNode::Enum(_)
                | AstNode::Operation(_)
                | AstNode::Entity { body: Some(_), .. }
        )
    });
    if !typed {
        return Ok(None);
    }
    // The app and the contract must derive the same semantic ids.
    if ast.metadata.namespace.is_none() {
        return Err("a model with typed declarations needs an @namespace".to_string());
    }
    let sources = serde_json::json!({ "model.sea": source }).to_string();
    let report = |diagnostics| {
        format!(
            "the application contract is invalid: {}",
            serde_json::to_string(&diagnostics).unwrap_or_default()
        )
    };
    let document = resolve_application_contract("model.sea", &sources).map_err(report)?;
    let graph = resolve_application_graph("model.sea", &sources).map_err(report)?;
    Ok(Some(Contract {
        graph,
        contract: document.contract,
    }))
}

impl Contract {
    /// Policies an operation enforces as preconditions; the flow compiler skips them.
    pub fn bound_policies(&self) -> IndexSet<crate::ConceptId> {
        self.contract
            .operations
            .iter()
            .flat_map(|operation| match &operation.access {
                AccessMode::PolicyGoverned { bindings } => bindings.as_slice(),
                AccessMode::Public => &[],
            })
            .map(|binding| binding.policy.clone())
            .collect()
    }

    /// TypeScript declarations for enums and records. Entity interfaces are `entity`.
    pub fn types(&self, names: &mut IndexSet<String>) -> Result<String, String> {
        let mut out = String::new();
        for declared in &self.contract.enums {
            let name = claim_type(names, pascal(&declared.name)?)?;
            let members: Vec<String> = declared.members.iter().map(|m| quote(&m.wire)).collect();
            out.push_str(&format!(
                "export type {name} = {};\n\n",
                members.join(" | ")
            ));
        }
        for record in &self.contract.records {
            let name = claim_type(names, pascal(&record.name)?)?;
            out.push_str(&self.interface(&name, &record.fields)?);
        }
        Ok(out)
    }

    /// `(interface, runtime shape)` of an entity with a typed body.
    pub fn entity(&self, name: &str, type_name: &str) -> Result<Option<(String, String)>, String> {
        let Some(entity) = self.contract.entities.iter().find(|e| e.name == name) else {
            return Ok(None);
        };
        if let Some(field) = entity.fields.iter().find(|f| f.default.is_some()) {
            return Err(format!(
                "entity '{name}' field '{}' has a default that the app would not apply",
                field.name
            ));
        }
        Ok(Some((
            self.interface(type_name, &entity.fields)?,
            self.shape(&entity.fields)?,
        )))
    }

    fn interface(&self, name: &str, fields: &[FieldContract]) -> Result<String, String> {
        let mut body = String::new();
        for field in fields {
            body.push_str(&format!(
                "  readonly {}{}: {};\n",
                quote(&field.name),
                if field.optional { "?" } else { "" },
                self.ts_type(&field.field_type)?
            ));
        }
        Ok(format!("export interface {name} {{\n{body}}}\n\n"))
    }

    fn ts_type(&self, field_type: &FieldType) -> Result<String, String> {
        Ok(match field_type {
            FieldType::Scalar { scalar } => match scalar {
                ScalarType::Int => "number".to_string(),
                ScalarType::Bool => "boolean".to_string(),
                // Decimals stay strings so no digits are lost.
                _ => "string".to_string(),
            },
            FieldType::Quantity { .. } | FieldType::EntityRef { .. } => "string".to_string(),
            FieldType::Enum { symbol } => {
                let declared = self.contract.enums.iter().find(|e| e.id == *symbol);
                pascal(
                    &declared
                        .ok_or_else(|| format!("unknown enum '{}'", symbol.0))?
                        .name,
                )?
            }
            FieldType::List { element } => format!("readonly ({})[]", self.ts_type(element)?),
        })
    }

    /// The value `app.ts` checks at run time.
    fn runtime_type(&self, field_type: &FieldType) -> Result<String, String> {
        Ok(match field_type {
            FieldType::Scalar { scalar } => quote(match scalar {
                ScalarType::String => "string",
                ScalarType::Int => "int",
                ScalarType::Decimal => "decimal",
                ScalarType::Bool => "bool",
                ScalarType::Timestamp => "timestamp",
                ScalarType::Uuid => "uuid",
            }),
            FieldType::Quantity { .. } => quote("decimal"),
            FieldType::EntityRef { .. } => quote("string"),
            FieldType::Enum { symbol } => {
                let declared = self.contract.enums.iter().find(|e| e.id == *symbol);
                let members: Vec<String> = declared
                    .ok_or_else(|| format!("unknown enum '{}'", symbol.0))?
                    .members
                    .iter()
                    .map(|m| quote(&m.wire))
                    .collect();
                format!("{{ oneOf: [{}] }}", members.join(", "))
            }
            FieldType::List { element } => {
                format!("{{ listOf: {} }}", self.runtime_type(element)?)
            }
        })
    }

    fn shape(&self, fields: &[FieldContract]) -> Result<String, String> {
        let mut rows = Vec::new();
        for field in fields {
            let mut row = format!(
                "type: {}, optional: {}",
                self.runtime_type(&field.field_type)?,
                field.optional
            );
            for constraint in &field.constraints {
                use FieldConstraint as C;
                row.push_str(&match constraint {
                    C::Min { value } => format!(", min: {}", quote(&value.to_string())),
                    C::Max { value } => format!(", max: {}", quote(&value.to_string())),
                    C::ExclusiveMin { value } => format!(", above: {}", quote(&value.to_string())),
                    C::ExclusiveMax { value } => format!(", below: {}", quote(&value.to_string())),
                    C::MinLength { value } => format!(", minLength: {value}"),
                    C::MaxLength { value } => format!(", maxLength: {value}"),
                    C::MinItems { value } => format!(", minItems: {value}"),
                    C::MaxItems { value } => format!(", maxItems: {value}"),
                    C::Pattern { .. } => {
                        return Err(format!(
                            "field '{}' has a pattern constraint that the app cannot enforce",
                            field.name
                        ))
                    }
                });
            }
            // Computed, so that `__proto__` is a field and not the object's prototype.
            rows.push(format!("[{}]: {{ {row} }}", quote(&field.name)));
        }
        Ok(format!("{{ {} }}", rows.join(", ")))
    }

    fn record(
        &self,
        id: &crate::application::ApplicationSymbolId,
    ) -> Result<RecordRef<'_>, String> {
        self.contract
            .records
            .iter()
            .find(|r| r.id == *id)
            .map(|r| RecordRef {
                name: &r.name,
                fields: &r.fields,
            })
            .ok_or_else(|| format!("unknown record '{}'", id.0))
    }

    /// `(capability, handler type, OPERATIONS row)`.
    pub fn operation(
        &self,
        operation: &OperationContract,
    ) -> Result<(String, String, String), String> {
        let name = &operation.name;
        if operation.direction != Direction::Inbound {
            return Err(format!(
                "operation '{name}': only direction inbound is supported, the app exposes every capability to callers"
            ));
        }
        let capability = format!("operation.{}", slug(name)?);
        let input = self.record(&operation.input)?;
        let output = self.record(&operation.output)?;
        let state = self
            .graph
            .all_entities()
            .into_iter()
            .find(|e| *e.id() == operation.state)
            .ok_or_else(|| format!("operation '{name}' has an unknown state entity"))?;
        let role = match &operation.actor {
            ActorRef::Anonymous => "null".to_string(),
            ActorRef::Role { role } => quote(
                self.graph
                    .get_role(role)
                    .ok_or_else(|| format!("operation '{name}' names an unknown role"))?
                    .name(),
            ),
        };
        let mut preconditions = Vec::new();
        if let AccessMode::PolicyGoverned { bindings } = &operation.access {
            for binding in bindings {
                let policy = self
                    .graph
                    .all_policies()
                    .into_iter()
                    .find(|p| p.id == binding.policy)
                    .ok_or_else(|| format!("operation '{name}' binds an unknown policy"))?;
                let holds = precondition(policy, input.fields)
                    .map_err(|why| format!("policy '{}': {why}", policy.name))?;
                preconditions.push(format!(
                    "{{ policy: {}, code: {}, holds: (i) => {holds} }}",
                    quote(&policy.name),
                    quote(&binding.failure_code)
                ));
            }
        }
        let invalid = operation
            .failures
            .iter()
            .find(|f| f.kinds.contains(&FailureKind::InputValidation))
            .map_or("invalid_input", |f| f.code.as_str());
        let handler = format!(
            "  readonly {}: (input: {}, context: HandlerContext) => {} | Promise<{}>;\n",
            quote(&capability),
            pascal(input.name)?,
            pascal(output.name)?,
            pascal(output.name)?,
        );
        let row = format!(
            "  {{\n    capability: {}, semanticId: {},\n    role: {role}, invalidCode: {},\n    input: {},\n    output: {},\n    preconditions: [{}],\n    guarantee: {},\n  }},\n",
            quote(&capability),
            quote(&format!("{}::{}", state.namespace(), state.name())),
            quote(invalid),
            self.shape(input.fields)?,
            self.shape(output.fields)?,
            preconditions.join(", "),
            quote(&guarantee(operation, state.name())),
        );
        Ok((capability, handler, row))
    }
}

struct RecordRef<'a> {
    name: &'a str,
    fields: &'a [FieldContract],
}

fn claim_type(names: &mut IndexSet<String>, name: String) -> Result<String, String> {
    if RESERVED.contains(&name.as_str()) || !names.insert(name.clone()) {
        return Err(format!("two declarations yield the same type '{name}'"));
    }
    Ok(name)
}

/// What only the handler's own storage can ensure. The host records it verbatim.
fn guarantee(operation: &OperationContract, state: &str) -> String {
    let effect = match operation.effect {
        EffectKind::Creates => "creates",
        EffectKind::Mutates => "mutates",
        EffectKind::Reads => "reads",
    };
    let transaction = match operation.transaction {
        TransactionBoundary::SingleAggregate => "single_aggregate",
        TransactionBoundary::ReadOnly => "read_only",
    };
    let idempotency = match &operation.idempotency {
        IdempotencyStrategy::KeyedBy { field } => format!("keyed_by {field}"),
        IdempotencyStrategy::Inherent => "inherent".to_string(),
        IdempotencyStrategy::NotApplicable(_) => "not_applicable".to_string(),
    };
    let concurrency = match &operation.concurrency {
        ConcurrencyStrategy::UniqueKey { field } => format!("unique_key {field}"),
        ConcurrencyStrategy::OptimisticVersion { field } => format!("optimistic_version {field}"),
        ConcurrencyStrategy::ReadSnapshot => "read_snapshot".to_string(),
    };
    format!(
        "effect {effect} {state}; transaction {transaction}; idempotency {idempotency}; concurrency {concurrency}; evidence operation_trace"
    )
}

/// A bound policy as a TypeScript boolean over the validated input `i`. Only required input
/// fields may be named, so the result is never unknown.
fn precondition(policy: &Policy, fields: &[FieldContract]) -> Result<String, String> {
    if policy.modality != PolicyModality::Obligation {
        return Err("only an Obligation can be enforced as a precondition".to_string());
    }
    condition(policy.expression(), fields)
}

const FORMS: &str = "a precondition may only compare a required input field with a literal, \
combined with and, or, not";

fn input_field<'a>(expr: &Expression, fields: &'a [FieldContract]) -> Option<&'a FieldContract> {
    let name = match expr {
        Expression::Variable(name) => name.strip_prefix("input.").unwrap_or(name),
        Expression::MemberAccess { object, member } if object == "input" => member,
        _ => return None,
    };
    fields.iter().find(|f| f.name == name && !f.optional)
}

fn condition(expr: &Expression, fields: &[FieldContract]) -> Result<String, String> {
    let is_bool = |f: &FieldContract| {
        f.field_type
            == FieldType::Scalar {
                scalar: ScalarType::Bool,
            }
    };
    if let Some(field) = input_field(expr, fields).filter(|f| is_bool(f)) {
        return Ok(format!("(i[{}] === true)", quote(&field.name)));
    }
    match expr {
        Expression::Unary {
            op: UnaryOp::Not,
            operand,
        } => Ok(format!("!{}", condition(operand, fields)?)),
        Expression::Binary { op, left, right } => {
            if let BinaryOp::And | BinaryOp::Or = op {
                let joiner = if *op == BinaryOp::And { "&&" } else { "||" };
                return Ok(format!(
                    "({} {joiner} {})",
                    condition(left, fields)?,
                    condition(right, fields)?
                ));
            }
            let mut operator = match op {
                BinaryOp::Equal => "===",
                BinaryOp::NotEqual => "!==",
                BinaryOp::LessThan => "<",
                BinaryOp::LessThanOrEqual => "<=",
                BinaryOp::GreaterThan => ">",
                BinaryOp::GreaterThanOrEqual => ">=",
                _ => return Err(FORMS.to_string()),
            };
            let (field, literal) = match (input_field(left, fields), input_field(right, fields)) {
                (Some(field), None) => (field, right),
                (None, Some(field)) => {
                    operator = match operator {
                        "<" => ">",
                        "<=" => ">=",
                        ">" => "<",
                        ">=" => "<=",
                        same => same,
                    };
                    (field, left)
                }
                _ => return Err(FORMS.to_string()),
            };
            let Expression::Literal(value) = literal.as_ref() else {
                return Err(FORMS.to_string());
            };
            comparison(field, operator, value)
        }
        _ => Err(FORMS.to_string()),
    }
}

fn comparison(
    field: &FieldContract,
    operator: &str,
    value: &serde_json::Value,
) -> Result<String, String> {
    use serde_json::Value;
    let access = format!("i[{}]", quote(&field.name));
    let equality = operator == "===" || operator == "!==";
    let exact = |number: &serde_json::Number| {
        // `check_policy_literals` has already refused a literal the parser would round.
        let text = number.to_string();
        if text.contains(['e', 'E']) {
            Err(format!("literal {text} cannot be compared exactly"))
        } else {
            Ok(text)
        }
    };
    match (&field.field_type, value) {
        (
            FieldType::Scalar {
                scalar: ScalarType::Int,
            },
            Value::Number(number),
        ) => Ok(format!("({access} {operator} {})", exact(number)?)),
        (
            FieldType::Scalar {
                scalar: ScalarType::Decimal,
            }
            | FieldType::Quantity { .. },
            Value::Number(number),
        ) => Ok(format!(
            "(compareDecimal({access}, {}) {operator} 0)",
            quote(&exact(number)?)
        )),
        (
            FieldType::Scalar {
                scalar: ScalarType::String,
            }
            | FieldType::Enum { .. },
            Value::String(text),
        ) if equality => Ok(format!("({access} {operator} {})", quote(text))),
        (
            FieldType::Scalar {
                scalar: ScalarType::Bool,
            },
            Value::Bool(flag),
        ) if equality => Ok(format!("({access} {operator} {flag})")),
        _ => Err(format!(
            "field '{}' cannot be compared with {value} in the app",
            field.name
        )),
    }
}
