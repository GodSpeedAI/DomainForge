//! Institution projection: what an organization's meaning asks of whoever realizes it.
//!
//! Reads units, roles, steps (flows that carry `@interaction`), policies and metrics from the
//! canonical graph and writes two documents:
//!
//! - `institution.json`: a *proposed* realization manifest. Every role is unbound. Choosing a
//!   person, an AI worker or a program for a role happens later, elsewhere, and never changes the
//!   meaning (or the `world_ref`).
//! - `event-map.json`: the operations and concepts an observed event may name in this world, each
//!   with the `declaration_key` a receiver can recompute.
//!
//! Whatever the model does not settle is reported in `gaps`; nothing is filled in. A gap with
//! `blocks: true` means the institution must not be activated. The step profile uses flow
//! annotations the grammar already accepts; there is no institution syntax.

use crate::concept_id::ConceptId;
use crate::feasibility::question::Entry;
use crate::feasibility::{self, Answer, Check, Doers, Fault, Question, Work};
use crate::graph::Graph;
use crate::projection::flows::{collect_flows, ResolvedFlow};
use crate::projection::sink::ArtifactSink;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub use crate::feasibility::Verdict;

pub const INSTITUTION_FILE: &str = "institution.json";
pub const EVENT_MAP_FILE: &str = "event-map.json";
pub const INSTITUTION_SCHEMA: &str = "domainforge-institution/v1";
pub const EVENT_MAP_SCHEMA: &str = "domainforge-event-map/v1";

const KINDS: [&str; 5] = ["intake", "work", "review", "decision", "settlement"];
const BASES: [&str; 3] = ["declared", "inferred", "unknown"];

pub fn emit(
    graph: &Graph,
    world_ref: &str,
    sink: &mut ArtifactSink,
) -> Result<Vec<String>, String> {
    let Built {
        institution,
        events,
        ..
    } = build(graph, world_ref)?;
    let text = |value: &Value| {
        let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
        Ok::<_, String>(format!("{text}\n"))
    };
    sink.write_together(&[
        (INSTITUTION_FILE, text(&institution)?),
        (EVENT_MAP_FILE, text(&events)?),
    ])?;
    Ok(vec![INSTITUTION_FILE.into(), EVENT_MAP_FILE.into()])
}

pub fn project_institution_in_memory(
    graph: &Graph,
    world_ref: &str,
) -> Result<BTreeMap<String, String>, String> {
    let mut map = BTreeMap::new();
    let mut sink = ArtifactSink::Memory {
        prefix: String::new(),
        map: &mut map,
    };
    emit(graph, world_ref, &mut sink)?;
    Ok(map)
}

/// Every step that checks or settles, and whether somebody without a hand in that work can do it. It comes out of the same reading
/// as the manifest and its gaps.
pub fn assignment_checks(graph: &Graph) -> Result<Vec<AssignmentCheck>, String> {
    Ok(build(graph, "")?.checks)
}

/// What [`feasibility`] says about one step, with where the step's result is declared.
#[derive(Debug, Clone)]
pub struct AssignmentCheck {
    pub step: String,
    pub namespace: String,
    pub apart_from: Vec<String>,
    pub verdict: Verdict,
    pub because: String,
}

/// Everybody the model names.
fn doers(graph: &Graph, person_only: &BTreeSet<&str>) -> Option<Doers> {
    let roles = graph.all_roles();
    let roles: BTreeSet<&str> = roles.iter().map(|r| r.name()).collect();
    let actors = graph.all_entity_instances();
    let actors = actors
        .iter()
        .filter(|a| a.entity_type() == "Actor")
        .map(|a| Entry::read(|f| a.get_field(f), a.name()));
    feasibility::question::doers(actors, &roles, person_only)
}

/// The question this model asks about who can do what.
fn question(graph: &Graph, steps: &[Step], blocked: BTreeSet<String>) -> Question {
    let work: Vec<Work> = steps
        .iter()
        .map(|s| Work {
            id: s.id.clone(),
            performed_by: s.performed_by.clone(),
            kind: s.kind.clone(),
            reviews: s.reviews.clone(),
            when: s.when.clone(),
            requires_person: s.requires_person,
            unclear: s.unclear,
        })
        .collect();
    let doers = doers(graph, &feasibility::question::person_only(&work));
    Question {
        work,
        apart: graph
            .all_policies()
            .iter()
            .filter_map(|p| separated(&p.tags).ok().flatten())
            .collect(),
        doers,
        blocked,
    }
}

struct Built {
    institution: Value,
    events: Value,
    checks: Vec<AssignmentCheck>,
}

struct Step {
    id: String,
    /// Something about it could not be read, or is missing: it may be a check. Used only to list it as one.
    unclear: bool,
    /// Where the step's result is declared.
    namespace: String,
    resource: String,
    from: String,
    to: String,
    performed_by: Option<String>,
    kind: String,
    after: Vec<String>,
    reviews: Option<String>,
    when: Option<String>,
    requires_person: bool,
    within_minutes: Option<Value>,
    evidence: Option<String>,
    basis: String,
    source: Vec<String>,
}

#[derive(Default)]
struct Gaps(Vec<Value>);

impl Gaps {
    fn add(&mut self, code: &str, element: &str, blocks: bool, meaning: String) {
        self.0
            .push(json!({"code": code, "element": element, "meaning": meaning, "blocks": blocks}));
    }
}

fn text(flow: &ResolvedFlow, key: &str) -> Option<String> {
    flow.annotations
        .get(key)?
        .as_str()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// A list annotation; a single string counts as a list of one.
fn list(flow: &ResolvedFlow, key: &str) -> Vec<String> {
    match flow.annotations.get(key) {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|v| v.as_str().map(|s| s.trim().to_string()))
            .filter(|s| !s.is_empty())
            .collect(),
        Some(Value::String(one)) if !one.trim().is_empty() => vec![one.trim().to_string()],
        _ => Vec::new(),
    }
}

/// What a step says in a form it cannot be read in. Dropping it would lose a check, so it blocks.
fn unreadable(flow: &ResolvedFlow) -> Vec<(&'static str, &'static str)> {
    let words = |v: &Value| v.as_str().is_some_and(|s| !s.trim().is_empty());
    let one = [
        "interaction",
        "performed_by",
        "kind",
        "reviews",
        "when",
        "requires",
        "evidence",
        "basis",
    ];
    let many = ["after", "source"];
    let wrong = |keys: &[&'static str], fits: &dyn Fn(&Value) -> bool, form: &'static str| {
        let bad = |key: &&&str| flow.annotations.get(**key).is_some_and(|v| !fits(v));
        let found: Vec<_> = keys.iter().filter(bad).map(|key| (*key, form)).collect();
        found
    };
    let mut found = wrong(&one, &words, "a text");
    let texts = |v: &Value| words(v) || v.as_array().is_some_and(|all| all.iter().all(words));
    found.extend(wrong(&many, &texts, "a list of texts"));
    let minutes = |v: &Value| v.as_f64().is_some_and(|n| n > 0.0);
    found.extend(wrong(&["within_minutes"], &minutes, "a number above zero"));
    found
}

/// `fact op value`, the only condition form a step may carry. EGM.md says what one means.
pub fn readable_condition(condition: &str) -> bool {
    ["!=", "<=", ">=", "=", "<", ">"].iter().any(|op| {
        condition.split_once(op).is_some_and(|(fact, value)| {
            let (fact, value) = (fact.trim(), value.trim());
            let quoted = ['"', '\'']
                .iter()
                .find_map(|q| value.strip_prefix(*q)?.strip_suffix(*q));
            // Without quotes a value is one word: `risk = low and urgent` is two conditions, not a value.
            let whole = match quoted {
                Some(inner) => !inner.trim().is_empty(),
                None => !value.is_empty() && !value.contains(char::is_whitespace),
            };
            whole
                && !quoted
                    .unwrap_or(value)
                    .contains(['=', '<', '>', '!', '"', '\''])
                && fact.starts_with(|c: char| c.is_ascii_alphabetic())
                && fact.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
    })
}

fn read_step(id: String, flow: &ResolvedFlow, gaps: &mut Gaps) -> Step {
    for (key, form) in unreadable(flow) {
        gaps.add(
            "UNREADABLE_ANNOTATION",
            &id,
            true,
            format!("Step {id} gives @{key} in a form that cannot be read; it must be {form}."),
        );
    }
    let kind = text(flow, "kind").unwrap_or_else(|| "unknown".into());
    if !KINDS.contains(&kind.as_str()) {
        gaps.add(
            "UNKNOWN_KIND",
            &id,
            true,
            format!("Step {id} has the kind {kind}, which is not one of {KINDS:?}."),
        );
    }
    let basis = text(flow, "basis").unwrap_or_else(|| "unknown".into());
    match basis.as_str() {
        "declared" => {}
        "inferred" => gaps.add(
            "STEP_INFERRED",
            &id,
            false,
            format!("Step {id} was read between the lines; no source states it outright."),
        ),
        other => gaps.add(
            "STEP_NOT_ESTABLISHED",
            &id,
            true,
            if BASES.contains(&other) {
                format!("Nobody has established that step {id} belongs to this organization.")
            } else {
                format!("Step {id} gives its basis as {other}, which is not one of {BASES:?}.")
            },
        ),
    }
    let when = text(flow, "when");
    if let Some(condition) = when.as_deref().filter(|c| !readable_condition(c)) {
        gaps.add(
            "UNREADABLE_CONDITION",
            &id,
            true,
            format!(
                "Step {id} applies when \"{condition}\", which is not one comparison over a fact."
            ),
        );
    }
    let requires = text(flow, "requires");
    if let Some(other) = requires.as_deref().filter(|r| *r != "person") {
        gaps.add(
            "UNKNOWN_REQUIREMENT",
            &id,
            true,
            format!("Step {id} requires {other}; only \"person\" can be required."),
        );
    }
    let performed_by = text(flow, "performed_by");
    if performed_by.is_none() {
        gaps.add(
            "STEP_WITHOUT_ROLE",
            &id,
            true,
            format!("Nobody is named as responsible for step {id}."),
        );
    }
    let source = list(flow, "source");
    if basis == "declared" && source.is_empty() {
        gaps.add(
            "DECLARED_WITHOUT_SOURCE",
            &id,
            true,
            format!("Step {id} is called declared, but no source is named for it."),
        );
    }
    Step {
        unclear: false,
        namespace: flow.resource_namespace.clone(),
        resource: flow.resource.clone(),
        from: flow.from.clone(),
        to: flow.to.clone(),
        performed_by,
        kind,
        after: list(flow, "after"),
        reviews: text(flow, "reviews"),
        when,
        requires_person: requires.as_deref() == Some("person"),
        within_minutes: flow.annotations.get("within_minutes").cloned(),
        evidence: text(flow, "evidence"),
        basis,
        source,
        id,
    }
}

/// Steps that can never start because they wait, directly or not, on themselves.
fn waiting_on_themselves(steps: &[Step]) -> Vec<String> {
    let known: BTreeSet<&str> = steps.iter().map(|s| s.id.as_str()).collect();
    let mut left: BTreeMap<&str, BTreeSet<&str>> = steps
        .iter()
        .map(|s| {
            let after = s.after.iter().map(String::as_str);
            (
                s.id.as_str(),
                after.filter(|a| known.contains(a)).collect::<BTreeSet<_>>(),
            )
        })
        .collect();
    loop {
        let ready: Vec<&str> = left
            .iter()
            .filter(|(_, after)| after.is_empty())
            .map(|(id, _)| *id)
            .collect();
        if ready.is_empty() {
            return left.keys().map(|id| id.to_string()).collect();
        }
        for id in ready {
            left.remove(id);
            left.values_mut().for_each(|after| {
                after.remove(id);
            });
        }
    }
}

fn check_steps(steps: &[Step], roles: &BTreeSet<String>, gaps: &mut Gaps) {
    let by_id: BTreeMap<&str, &Step> = steps.iter().map(|s| (s.id.as_str(), s)).collect();
    if steps.is_empty() {
        gaps.add(
            "NO_STEPS",
            "",
            true,
            "The model names no steps, so there is nothing an institution could do.".into(),
        );
        return;
    }
    let mut seen = BTreeSet::new();
    for s in steps {
        let id = &s.id;
        if !seen.insert(id) {
            gaps.add(
                "STEP_TWICE",
                id,
                true,
                format!("Two steps are called {id}."),
            );
        }
        if let Some(role) = s.performed_by.as_ref().filter(|r| !roles.contains(*r)) {
            gaps.add(
                "UNKNOWN_ROLE",
                id,
                true,
                format!("Step {id} is given to {role}, which is not a declared role."),
            );
        }
        for other in s.after.iter().chain(s.reviews.iter()) {
            if !by_id.contains_key(other.as_str()) {
                gaps.add(
                    "UNKNOWN_STEP",
                    id,
                    true,
                    format!("Step {id} refers to step {other}, which does not exist."),
                );
            }
        }
        if s.kind == "review" && s.reviews.is_none() {
            gaps.add(
                "REVIEW_OF_NOTHING",
                id,
                true,
                format!("Step {id} is a review but does not say what it reviews."),
            );
        }
        if let Some(reviewed) = s.reviews.as_deref().and_then(|r| by_id.get(r)) {
            if s.performed_by.is_some() && reviewed.performed_by == s.performed_by {
                gaps.add(
                    "SELF_REVIEW",
                    id,
                    true,
                    format!(
                        "{} would review its own work: it does {} and also reviews it in {id}.",
                        s.performed_by.as_deref().unwrap_or_default(),
                        reviewed.id
                    ),
                );
            }
        }
        if s.kind == "decision" && !steps.iter().any(|r| r.reviews.as_ref() == Some(id)) {
            gaps.add(
                "DECISION_UNREVIEWED",
                id,
                false,
                format!("Nobody reviews the decision made in step {id}."),
            );
        }
    }
    let stuck = waiting_on_themselves(steps);
    if !stuck.is_empty() {
        gaps.add(
            "STEPS_WAIT_ON_EACH_OTHER",
            &stuck.join(","),
            true,
            format!(
                "These steps can never start, because each waits on another: {}.",
                stuck.join(", ")
            ),
        );
    }
    if !steps.iter().any(|s| s.kind == "settlement") {
        gaps.add(
            "NO_SETTLEMENT",
            "",
            false,
            "No step settles whether the outcome was reached.".into(),
        );
    }
}

/// The two roles a `separates:A|B` tag keeps apart. A rule keeps one pair apart; `Err` when it says anything else.
fn separated(tags: &[String]) -> Result<Option<(String, String)>, ()> {
    let mut said = tags.iter().filter_map(|t| t.strip_prefix("separates:"));
    let Some(pair) = said.next() else {
        return Ok(None);
    };
    let (a, b) = pair.split_once('|').ok_or(())?;
    let (a, b) = (a.trim().to_string(), b.trim().to_string());
    if said.next().is_some() || a.is_empty() || b.is_empty() || a == b || b.contains('|') {
        return Err(());
    }
    Ok(Some((a, b)))
}

/// Steps, rules and bindings name a role or a unit by its name alone, so one name may stand for one thing only.
fn named_twice<'a>(kind: &str, names: impl Iterator<Item = &'a str>, gaps: &mut Gaps) {
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    names.for_each(|name| *seen.entry(name).or_default() += 1);
    for name in seen.iter().filter(|(_, n)| **n > 1).map(|(name, _)| name) {
        gaps.add(
            "NAME_TWICE",
            name,
            true,
            format!("Two {kind} are called {name}, so nobody can tell which one is meant."),
        );
    }
}

fn build(graph: &Graph, world_ref: &str) -> Result<Built, String> {
    let mut gaps = Gaps::default();
    let concept = |ns: &str, name: &str| {
        (
            format!("{ns}::{name}"),
            format!("concept:{}", ConceptId::from_concept(ns, name)),
        )
    };

    let mut steps = Vec::new();
    let mut flow_relations = Vec::new();
    let mut other_flows = 0usize;
    for flow in &collect_flows(graph)? {
        let is_interaction = flow.annotations.contains_key("interaction");
        if is_interaction {
            let id = text(flow, "interaction").unwrap_or_else(|| flow.resource.clone());
            let before = gaps.0.len();
            let mut step = read_step(id, flow, &mut gaps);
            step.unclear = gaps.0[before..].iter().any(|g| g["blocks"] == true);
            steps.push(step);
        }
        if let Some(kind) = text(flow, "relation") {
            flow_relations.push((
                flow.from.clone(),
                flow.to.clone(),
                kind,
                flow.resource.clone(),
                flow.resource_namespace.clone(),
            ));
        } else if !is_interaction {
            other_flows += 1;
        }
    }
    steps.sort_by(|a, b| a.id.cmp(&b.id));
    flow_relations.sort();

    let role_names: BTreeSet<String> = graph
        .all_roles()
        .iter()
        .map(|r| r.name().to_string())
        .collect();
    check_steps(&steps, &role_names, &mut gaps);
    let all_roles = graph.all_roles();
    named_twice("roles", all_roles.iter().map(|r| r.name()), &mut gaps);

    // Policies, and the pairs of roles they keep apart.
    let mut policies = Vec::new();
    let mut apart: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut declared: Vec<_> = graph.all_policies();
    declared.sort_by(|a, b| (&a.namespace, &a.name).cmp(&(&b.namespace, &b.name)));
    for p in declared {
        let (semantic_ref, key) = concept(&p.namespace, &p.name);
        let pair = separated(&p.tags).unwrap_or_else(|()| {
            gaps.add(
                "UNREADABLE_SEPARATION",
                &p.name,
                true,
                format!(
                    "Rule {} must keep exactly one pair of roles apart, written separates:A|B.",
                    p.name
                ),
            );
            None
        });
        if let Some((a, b)) = &pair {
            for role in [a, b] {
                if !role_names.contains(role) {
                    gaps.add(
                        "UNKNOWN_ROLE",
                        &p.name,
                        true,
                        format!(
                            "Rule {} keeps {role} apart, which is not a declared role.",
                            p.name
                        ),
                    );
                }
            }
            apart.entry(a.clone()).or_default().insert(b.clone());
            apart.entry(b.clone()).or_default().insert(a.clone());
        }
        policies.push(json!({
            "name": p.name, "semantic_ref": semantic_ref, "declaration_key": key,
            "kind": format!("{:?}", p.kind), "modality": format!("{:?}", p.modality),
            "rationale": p.rationale, "tags": p.tags,
            "separates": pair.map(|(a, b)| vec![a, b]),
        }));
    }

    // Roles, and the units they act for.
    let mut units: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    let mut units_of: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let ends: BTreeSet<&str> = steps
        .iter()
        .flat_map(|s| [s.from.as_str(), s.to.as_str()])
        .collect();
    for e in graph.all_entities() {
        let names = graph.role_names_for_entity(e.id());
        // An entity with a key is a record the organization keeps, not a part of the organization.
        if graph.entity_contract(e.id()).is_some() || (names.is_empty() && !ends.contains(e.name()))
        {
            continue;
        }
        for role in &names {
            units_of
                .entry(role.clone())
                .or_default()
                .insert(e.name().to_string());
        }
        units.insert(
            (e.name().to_string(), e.namespace().to_string()),
            names.into_iter().collect(),
        );
    }
    named_twice(
        "units",
        units.keys().map(|(name, _)| name.as_str()),
        &mut gaps,
    );
    let mut roles = Vec::new();
    let mut all_roles = graph.all_roles();
    all_roles.sort_by(|a, b| (a.name(), a.namespace()).cmp(&(b.name(), b.namespace())));
    for r in all_roles {
        let name = r.name();
        let mine: Vec<&Step> = steps
            .iter()
            .filter(|s| s.performed_by.as_deref() == Some(name))
            .collect();
        if mine.is_empty() {
            gaps.add(
                "ROLE_WITHOUT_WORK",
                name,
                false,
                format!("No step is given to {name}."),
            );
        }
        // Whoever reviews a step stays apart from whoever does it.
        let mut independent = apart.remove(name).unwrap_or_default();
        for s in &steps {
            let Some(reviewed) = s
                .reviews
                .as_deref()
                .and_then(|id| steps.iter().find(|o| o.id == id))
            else {
                continue;
            };
            let pair = (s.performed_by.as_deref(), reviewed.performed_by.as_deref());
            match pair {
                (Some(a), Some(b)) if a == name && b != name => independent.insert(b.to_string()),
                (Some(a), Some(b)) if b == name && a != name => independent.insert(a.to_string()),
                _ => false,
            };
        }
        let person_only = mine.iter().any(|s| s.requires_person);
        let (semantic_ref, key) = concept(r.namespace(), name);
        roles.push(json!({
            "name": name, "semantic_ref": semantic_ref, "declaration_key": key,
            "units": units_of.get(name).cloned().unwrap_or_default(),
            "performs": mine.iter().filter(|s| s.reviews.is_none()).map(|s| &s.id).collect::<Vec<_>>(),
            "reviews": mine.iter().filter(|s| s.reviews.is_some()).map(|s| &s.id).collect::<Vec<_>>(),
            "independent_of": independent,
            "may_be": if person_only { vec!["person"] } else { vec!["person", "expert", "program"] },
            "binding": null,
        }));
    }

    let mut concepts: BTreeMap<String, (String, &str)> = BTreeMap::new();
    let mut declare = |ns: &str, name: &str, kind: &'static str| {
        let (semantic_ref, key) = concept(ns, name);
        concepts.entry(semantic_ref).or_insert((key, kind));
    };
    for e in graph.all_entities() {
        declare(e.namespace(), e.name(), "entity");
    }
    for r in graph.all_roles() {
        declare(r.namespace(), r.name(), "role");
    }
    for r in graph.all_resources() {
        declare(r.namespace(), r.name(), "resource");
    }
    for p in graph.all_policies() {
        declare(&p.namespace, &p.name, "policy");
    }
    for rel in graph.all_relations() {
        declare(rel.namespace(), rel.name(), "relation");
    }

    let all_resources = graph.all_resources();
    named_twice(
        "resources",
        all_resources.iter().map(|r| r.name()),
        &mut gaps,
    );
    let resource_names: BTreeSet<String> =
        all_resources.iter().map(|r| r.name().to_string()).collect();
    let mut resources: Vec<Value> = graph
        .all_resources()
        .iter()
        .map(|r| {
            let (semantic_ref, key) = concept(r.namespace(), r.name());
            json!({
                "name": r.name(),
                "unit": r.unit().symbol(),
                "semantic_ref": semantic_ref,
                "declaration_key": key,
            })
        })
        .collect();
    resources.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));

    let mut relations: Vec<Value> = Vec::new();
    let mut declared_relations = graph.all_relations();
    declared_relations.sort_by(|a, b| (a.namespace(), a.name()).cmp(&(b.namespace(), b.name())));
    for rel in declared_relations {
        let (semantic_ref, key) = concept(rel.namespace(), rel.name());
        let from = graph
            .get_role(rel.subject_role())
            .map(|r| r.name().to_string())
            .unwrap_or_else(|| {
                gaps.add(
                    "UNKNOWN_ROLE",
                    rel.name(),
                    true,
                    format!(
                        "Relation {} references unknown subject role {}.",
                        rel.name(),
                        rel.subject_role()
                    ),
                );
                rel.subject_role().to_string()
            });
        let to = graph
            .get_role(rel.object_role())
            .map(|r| r.name().to_string())
            .unwrap_or_else(|| {
                gaps.add(
                    "UNKNOWN_ROLE",
                    rel.name(),
                    true,
                    format!(
                        "Relation {} references unknown object role {}.",
                        rel.name(),
                        rel.object_role()
                    ),
                );
                rel.object_role().to_string()
            });
        let via = rel.via_flow().and_then(|vid| {
            graph
                .get_resource(vid)
                .map(|r| r.name().to_string())
                .or_else(|| {
                    graph
                        .get_flow(vid)
                        .and_then(|f| graph.get_resource(f.resource_id()))
                        .map(|r| r.name().to_string())
                })
                .or_else(|| {
                    gaps.add(
                        "UNKNOWN_RESOURCE",
                        rel.name(),
                        true,
                        format!("Relation {} names unknown resource {vid}.", rel.name()),
                    );
                    None
                })
        });
        relations.push(json!({
            "name": rel.name(),
            "semantic_ref": semantic_ref,
            "declaration_key": key,
            "from": from,
            "to": to,
            "kind": rel.predicate(),
            "via": via,
        }));
    }
    for (from, to, kind, resource, ns) in &flow_relations {
        let (semantic_ref, key) = concept(ns, resource);
        relations.push(json!({
            "name": format!("{from}:{kind}:{to}"),
            "semantic_ref": semantic_ref,
            "declaration_key": key,
            "from": from,
            "to": to,
            "kind": kind,
            "via": resource,
        }));
    }

    let mut step_id_counts: BTreeMap<&str, usize> = BTreeMap::new();
    for s in &steps {
        *step_id_counts.entry(s.id.as_str()).or_insert(0) += 1;
    }

    let mut actors: Vec<Value> = Vec::new();
    let mut duties: Vec<Value> = Vec::new();
    let mut capacities: Vec<Value> = Vec::new();
    let mut commitments: Vec<Value> = Vec::new();
    let mut entity_instances = graph.all_entity_instances();
    entity_instances.sort_by(|a, b| {
        (a.entity_type(), a.namespace(), a.name()).cmp(&(b.entity_type(), b.namespace(), b.name()))
    });
    for inst in entity_instances {
        let semantic_ref = format!("{}::{}", inst.namespace(), inst.name());
        let key = format!("concept:{}", inst.id());
        let mut obj = serde_json::Map::new();
        let mut sorted_fields: Vec<(&String, &Value)> = inst.fields().iter().collect();
        sorted_fields.sort_by(|a, b| a.0.cmp(b.0));
        for (k, v) in sorted_fields {
            obj.insert(k.clone(), v.clone());
        }
        // Insert generated identity metadata last so untyped instance fields cannot overwrite it.
        obj.insert("id".into(), json!(inst.name()));
        obj.insert("semantic_ref".into(), json!(semantic_ref));
        obj.insert("declaration_key".into(), json!(key));
        match inst.entity_type() {
            "Actor" => {
                match inst.get_field("role") {
                    Some(val) => match val.as_str() {
                        Some(role) if !role_names.contains(role) => {
                            gaps.add(
                                "UNKNOWN_ROLE",
                                inst.name(),
                                true,
                                format!("Actor {} references unknown role {role}.", inst.name()),
                            );
                        }
                        None => {
                            gaps.add(
                                "UNKNOWN_ROLE",
                                inst.name(),
                                true,
                                format!(
                                    "Actor {} has non-string role reference {val}.",
                                    inst.name()
                                ),
                            );
                        }
                        Some(_) => {}
                    },
                    None => {
                        gaps.add(
                            "UNKNOWN_ROLE",
                            inst.name(),
                            true,
                            format!("Actor {} is missing required role reference.", inst.name()),
                        );
                    }
                }
                actors.push(Value::Object(obj));
            }
            "StandingDuty" => {
                match inst.get_field("owner") {
                    Some(val) => match val.as_str() {
                        Some(owner) if !role_names.contains(owner) => {
                            gaps.add(
                                "UNKNOWN_ROLE",
                                inst.name(),
                                true,
                                format!(
                                    "StandingDuty {} names unknown owner role {owner}.",
                                    inst.name()
                                ),
                            );
                        }
                        None => {
                            gaps.add(
                                "UNKNOWN_ROLE",
                                inst.name(),
                                true,
                                format!(
                                    "StandingDuty {} has non-string owner reference {val}.",
                                    inst.name()
                                ),
                            );
                        }
                        Some(_) => {}
                    },
                    None => {
                        gaps.add(
                            "UNKNOWN_ROLE",
                            inst.name(),
                            true,
                            format!(
                                "StandingDuty {} is missing required owner role reference.",
                                inst.name()
                            ),
                        );
                    }
                }
                duties.push(Value::Object(obj));
            }
            "ResourceCapacity" => {
                match inst.get_field("resource") {
                    Some(val) => match val.as_str() {
                        Some(res) if !resource_names.contains(res) => {
                            gaps.add(
                                "UNKNOWN_RESOURCE",
                                inst.name(),
                                true,
                                format!(
                                    "ResourceCapacity {} names unknown resource {res}.",
                                    inst.name()
                                ),
                            );
                        }
                        None => {
                            gaps.add(
                                "UNKNOWN_RESOURCE",
                                inst.name(),
                                true,
                                format!(
                                    "ResourceCapacity {} has non-string resource reference {val}.",
                                    inst.name()
                                ),
                            );
                        }
                        Some(_) => {}
                    },
                    None => {
                        gaps.add(
                            "UNKNOWN_RESOURCE",
                            inst.name(),
                            true,
                            format!(
                                "ResourceCapacity {} is missing required resource reference.",
                                inst.name()
                            ),
                        );
                    }
                }
                capacities.push(Value::Object(obj));
            }
            "Commitment" => {
                match inst.get_field("owner") {
                    Some(val) => match val.as_str() {
                        Some(owner) if owner.trim().is_empty() || !role_names.contains(owner) => {
                            gaps.add(
                                "UNKNOWN_ROLE",
                                inst.name(),
                                true,
                                format!(
                                    "Commitment {} names unknown owner role {owner}.",
                                    inst.name()
                                ),
                            );
                        }
                        None => {
                            gaps.add(
                                "UNKNOWN_ROLE",
                                inst.name(),
                                true,
                                format!(
                                    "Commitment {} has non-string owner reference {val}.",
                                    inst.name()
                                ),
                            );
                        }
                        Some(_) => {}
                    },
                    None => {
                        gaps.add(
                            "UNKNOWN_ROLE",
                            inst.name(),
                            true,
                            format!(
                                "Commitment {} is missing required owner role reference.",
                                inst.name()
                            ),
                        );
                    }
                }
                match inst.get_field("interaction") {
                    Some(val) => match val.as_str() {
                        Some(inter) if inter.trim().is_empty() => {
                            gaps.add(
                                "UNKNOWN_INTERACTION",
                                inst.name(),
                                true,
                                format!(
                                    "Commitment {} has empty interaction reference.",
                                    inst.name()
                                ),
                            );
                        }
                        Some(inter) => match step_id_counts.get(inter).copied().unwrap_or(0) {
                            0 => {
                                gaps.add(
                                    "UNKNOWN_INTERACTION",
                                    inst.name(),
                                    true,
                                    format!(
                                        "Commitment {} names unknown interaction {inter}.",
                                        inst.name()
                                    ),
                                );
                            }
                            1 => {}
                            n => {
                                gaps.add(
                                    "AMBIGUOUS_INTERACTION",
                                    inst.name(),
                                    true,
                                    format!(
                                        "Commitment {} references ambiguous interaction {inter} matching {n} steps.",
                                        inst.name()
                                    ),
                                );
                            }
                        },
                        None => {
                            gaps.add(
                                "UNKNOWN_INTERACTION",
                                inst.name(),
                                true,
                                format!(
                                    "Commitment {} has non-string interaction reference {val}.",
                                    inst.name()
                                ),
                            );
                        }
                    },
                    None => {
                        gaps.add(
                            "UNKNOWN_INTERACTION",
                            inst.name(),
                            true,
                            format!(
                                "Commitment {} is missing required interaction reference.",
                                inst.name()
                            ),
                        );
                    }
                }
                commitments.push(Value::Object(obj));
            }
            _ => {}
        }
    }

    let namespace = root_namespace(graph);
    let interactions: Vec<Value> = steps
        .iter()
        .map(|s| {
            let (semantic_ref, key) = concept(&s.namespace, &s.resource);
            json!({
                "id": s.id, "semantic_ref": semantic_ref, "declaration_key": key,
                "resource": s.resource, "from": s.from, "to": s.to,
                "performed_by": s.performed_by, "kind": s.kind, "after": s.after,
                "reviews": s.reviews, "when": s.when, "requires_person": s.requires_person,
                "within_minutes": s.within_minutes, "evidence": s.evidence,
                "basis": s.basis, "source": s.source,
            })
        })
        .collect();
    for s in &steps {
        if let Some(within) = &s.within_minutes {
            let (semantic_ref, key) = concept(&s.namespace, &s.resource);
            commitments.push(json!({
                "id": format!("sla:{}", s.id),
                "interaction": s.id,
                "role": s.performed_by,
                "within_minutes": within,
                "semantic_ref": semantic_ref,
                "declaration_key": key,
            }));
        }
    }
    let evidence_rules: Vec<Value> = steps
        .iter()
        .filter_map(|s| {
            let rule = s.evidence.as_ref()?;
            let (semantic_ref, key) = concept(&s.namespace, &s.resource);
            Some(json!({
                "interaction": s.id,
                "role": s.performed_by,
                "rule": rule,
                "semantic_ref": semantic_ref,
                "declaration_key": key,
            }))
        })
        .collect();
    let mut measures: Vec<Value> = graph
        .all_metrics()
        .iter()
        .map(|m| json!({"name": m.name, "semantic_ref": concept(&m.namespace, &m.name).0}))
        .collect();
    measures.sort_by_key(|m| m["name"].to_string());

    // Last, when everything that can block the model is known. A review of one's own step is a clear answer, not an unclear model.
    let blocked = gaps.0.iter().filter(|g| g["blocks"] == true);
    let blocked = blocked
        .filter_map(|g| g["code"].as_str())
        .filter(|code| !feasibility::DECIDED_HERE.contains(code))
        .map(str::to_string)
        .collect();
    let Answer { checks, faults, .. } = feasibility::assess(&question(graph, &steps, blocked));
    let declared: BTreeMap<&str, &str> = steps
        .iter()
        .map(|s| (s.id.as_str(), s.namespace.as_str()))
        .collect();
    let mut checks: Vec<AssignmentCheck> = checks
        .into_iter()
        .map(
            |Check {
                 step,
                 apart_from,
                 verdict,
                 because,
                 ..
             }| AssignmentCheck {
                namespace: declared[step.as_str()].to_string(),
                step,
                apart_from,
                verdict,
                because,
            },
        )
        .collect();
    for Fault {
        code,
        element,
        meaning,
    } in faults
    {
        gaps.add(code, &element, true, meaning);
    }
    // Nothing holds in a model that is blocked, whatever blocks it.
    if let Some(gap) = gaps.0.iter().find(|g| g["blocks"] == true) {
        for c in checks.iter_mut().filter(|c| c.verdict == Verdict::Holds) {
            c.verdict = Verdict::Open;
            c.because = format!("the model has to be settled first: {}", gap["code"]);
        }
    }

    let institution = json!({
        "schema_version": INSTITUTION_SCHEMA, "status": "proposed",
        "namespace": namespace, "world_ref": world_ref,
        "units": units.iter().map(|((name, ns), roles)| {
            let (semantic_ref, key) = concept(ns, name);
            json!({"name": name, "semantic_ref": semantic_ref, "declaration_key": key, "roles": roles})
        }).collect::<Vec<_>>(),
        "actors": actors,
        "relations": relations,
        "roles": roles, "interactions": interactions, "policies": policies, "measures": measures,
        "resources": resources,
        "capacities": capacities,
        "duties": duties,
        "commitments": commitments,
        "evidence_rules": evidence_rules,
        "gaps": &gaps.0,
        "not_carried": {"flows_without_interaction": other_flows},
    });
    let events = json!({
        "schema_version": EVENT_MAP_SCHEMA, "namespace": namespace, "world_ref": world_ref,
        "operations": steps.iter().map(|s| {
            let (semantic_ref, key) = concept(&s.namespace, &s.resource);
            json!({"operation": s.id, "semantic_ref": semantic_ref, "declaration_key": key,
                   "role": s.performed_by, "source": s.source})
        }).collect::<Vec<_>>(),
        "concepts": concepts.iter().map(|(semantic_ref, (key, kind))| {
            json!({"semantic_ref": semantic_ref, "declaration_key": key, "kind": kind})
        }).collect::<Vec<_>>(),
    });
    Ok(Built {
        institution,
        events,
        checks,
    })
}

/// The namespace of the entry file: the one every imported namespace extends, else the first.
pub(crate) fn root_namespace(graph: &Graph) -> String {
    let all: BTreeSet<String> = graph
        .all_entities()
        .iter()
        .map(|e| e.namespace().to_string())
        .chain(graph.all_roles().iter().map(|r| r.namespace().to_string()))
        .chain(
            graph
                .all_resources()
                .iter()
                .map(|r| r.namespace().to_string()),
        )
        .collect();
    all.iter()
        .find(|ns| {
            all.iter()
                .all(|other| other == *ns || other.starts_with(&format!("{ns}.")))
        })
        .or_else(|| all.iter().next())
        .cloned()
        .unwrap_or_else(|| "default".into())
}
