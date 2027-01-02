//! The question as a runtime asks it: an `institution.json`, who holds which role now, and what has happened in a case already.
//! JSON in, JSON out, and the same rule as for a model. `docs/reference/feasibility.md` describes both documents.

use super::{assess, one_name, Answer, Doers, Question, Verdict, Work, DECIDED_HERE};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const ANSWER_SCHEMA: &str = "domainforge-feasibility/v1";

/// What an entry says in one field. Only `Said` is ground for an answer; blank is as unclear as what is no text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Field {
    Said(String),
    Missing,
    Unclear,
}

impl Field {
    fn read(value: Option<&Value>) -> Self {
        match value.map(|v| v.as_str().map(str::trim)) {
            None => Field::Missing,
            Some(Some(text)) if !text.is_empty() => Field::Said(text.to_string()),
            Some(_) => Field::Unclear,
        }
    }
}

/// One line of who does what, from a model or from a runtime.
#[derive(Debug, Clone)]
pub struct Entry {
    pub role: Field,
    pub who: Field,
    pub substrate: Field,
}

impl Entry {
    /// `name` is who is meant where no `participant` is given.
    pub fn read<'a>(get: impl Fn(&str) -> Option<&'a Value>, name: &str) -> Self {
        Entry {
            role: Field::read(get("role")),
            who: match Field::read(get("participant")) {
                Field::Missing => Field::Said(name.to_string()),
                said => said,
            },
            substrate: Field::read(get("substrate")),
        }
    }
}

/// Everybody who is named, or `None` if only one of the entries leaves open who it is, for which role, or whether it is a person
/// where one is needed: that one may be just who is missing. The one reader of who does what.
pub fn doers(
    entries: impl IntoIterator<Item = Entry>,
    roles: &BTreeSet<&str>,
    person_only: &BTreeSet<&str>,
) -> Option<Doers> {
    let mut out = Doers::new();
    for entry in entries {
        let (Field::Said(role), Field::Said(who)) = (entry.role, entry.who) else {
            return None;
        };
        if !roles.contains(role.as_str()) {
            return None;
        }
        let needs_person = person_only.contains(role.as_str());
        let holders = out.entry(role).or_default();
        if needs_person {
            match &entry.substrate {
                Field::Said(s) if s == "person" => {}
                Field::Said(s) if s == "expert" || s == "program" => continue,
                _ => return None,
            }
        }
        holders.insert(one_name(&who));
    }
    Some(out)
}

/// The roles that have a step only a person may do.
pub fn person_only(work: &[Work]) -> BTreeSet<&str> {
    work.iter()
        .filter(|w| w.requires_person)
        .filter_map(|w| w.performed_by.as_deref())
        .collect()
}

/// Names and accounts that stand for one doer. Whoever shares either with somebody is taken for the same: two that are really
/// different are then kept apart once too often, and never once too little.
#[derive(Default)]
struct People {
    /// For each name or account, which doer it is.
    known: BTreeMap<String, usize>,
    /// How each doer is written. A doer that turned out to be another one points to it.
    written: Vec<Result<String, usize>>,
}

impl People {
    fn root(&self, mut n: usize) -> usize {
        while let Err(other) = self.written[n] {
            n = other;
        }
        n
    }
    fn meet(&mut self, name: &str, account: Option<&str>) {
        // An account is taken as it is written: two that differ in their case are two.
        let keys = [
            Some(format!("name:{}", one_name(name))),
            account.map(|a| format!("account:{a}")),
        ];
        let mut is = None;
        for key in keys.into_iter().flatten() {
            let found = self.known.get(&key).map(|n| self.root(*n));
            let here = match (is, found) {
                (None, Some(n)) => n,
                (None, None) => {
                    self.written.push(Ok(name.trim().to_string()));
                    self.written.len() - 1
                }
                (Some(n), Some(other)) if other != n => {
                    self.written[other] = Err(n);
                    n
                }
                (Some(n), _) => n,
            };
            self.known.insert(key, here);
            is = Some(here);
        }
    }
    fn of(&self, name: &str) -> String {
        match self.known.get(&format!("name:{}", one_name(name))) {
            Some(n) => self.written[self.root(*n)].clone().unwrap_or_default(),
            None => name.to_string(),
        }
    }
}

fn text<'a>(value: &'a Value, field: &str, of: &str) -> Result<&'a str, String> {
    value[field]
        .as_str()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .ok_or_else(|| format!("{of} needs `{field}` as text"))
}
fn optional<'a>(value: &'a Value, field: &str, of: &str) -> Result<Option<&'a str>, String> {
    match &value[field] {
        Value::Null => Ok(None),
        Value::String(t) if !t.trim().is_empty() => Ok(Some(t.trim())),
        _ => Err(format!("`{field}` of {of} has to be text")),
    }
}
fn list<'a>(value: &'a Value, field: &str) -> Result<&'a [Value], String> {
    match &value[field] {
        Value::Array(all) => Ok(all),
        Value::Null => Ok(&[]),
        _ => Err(format!("`{field}` has to be a list")),
    }
}
/// A misspelled field would otherwise be a question nobody notices was not asked.
fn only(value: &Value, fields: &[&str], of: &str) -> Result<(), String> {
    let Some(map) = value.as_object() else {
        return Err(format!("{of} has to be an object"));
    };
    match map.keys().find(|k| !fields.contains(&k.as_str())) {
        Some(other) => Err(format!("{of} has no field `{other}`")),
        None => Ok(()),
    }
}

fn read_work(institution: &Value) -> Result<Vec<Work>, String> {
    let Value::Array(all) = &institution["interactions"] else {
        return Err("This is no institution.json: it has no `interactions`".into());
    };
    let mut seen = BTreeSet::new();
    all.iter()
        .map(|i| {
            let id = text(i, "id", "A step")?;
            if !seen.insert(id) {
                return Err(format!("Two steps are called {id}"));
            }
            let kind = text(i, "kind", id)?;
            Ok(Work {
                id: id.to_string(),
                performed_by: optional(i, "performed_by", id)?.map(str::to_string),
                kind: kind.to_string(),
                reviews: optional(i, "reviews", id)?.map(str::to_string),
                when: optional(i, "when", id)?.map(str::to_string),
                requires_person: match &i["requires_person"] {
                    Value::Null => false,
                    Value::Bool(b) => *b,
                    _ => return Err(format!("`requires_person` of {id} has to be true or false")),
                },
                unclear: !["work", "review", "settlement"].contains(&kind),
            })
        })
        .collect()
}

/// Who holds each role now, as the runtime says. What cannot be read is an error here: the one who asks can put it right.
fn read_holders(
    holders: &Value,
    roles: &BTreeSet<&str>,
    people: &mut People,
) -> Result<Vec<Entry>, String> {
    let Some(map) = holders.as_object() else {
        return Err("`holders` has to name a list for each role".into());
    };
    let mut entries = Vec::new();
    for (role, all) in map {
        if !roles.contains(role.as_str()) {
            return Err(format!("There is no role {role}"));
        }
        let Value::Array(all) = all else {
            return Err(format!("`holders` has to name a list for {role}"));
        };
        for one in all {
            let of = format!("A holder of {role}");
            only(one, &["participant", "account", "substrate"], &of)?;
            let substrate = text(one, "substrate", &of)?;
            match substrate {
                "unassigned" => continue,
                "person" | "expert" | "program" | "institution" => {}
                other => return Err(format!("{of} cannot be a {other}")),
            }
            let who = text(one, "participant", &of)?;
            people.meet(who, optional(one, "account", &of)?);
            entries.push(Entry {
                role: Field::Said(role.clone()),
                who: Field::Said(who.to_string()),
                substrate: Field::Said(substrate.to_string()),
            });
        }
    }
    Ok(entries)
}

/// What has happened in a case. A step that was done has its doer for good: it gets a role of its own that only this one can hold,
/// so the rule needs to know nothing about cases. Steps that will not happen are left out, with every check of them.
fn in_case(
    case: &Value,
    work: &mut Vec<Work>,
    apart: &mut Vec<(String, String)>,
    people: &mut People,
) -> Result<Vec<(String, String)>, String> {
    only(case, &["done", "skipped"], "`case`")?;
    let mut done: BTreeMap<String, String> = BTreeMap::new();
    for one in list(case, "done")? {
        only(
            one,
            &["step", "participant", "account"],
            "A step that was done",
        )?;
        let step = text(one, "step", "A step that was done")?;
        let who = text(one, "participant", step)?;
        if !work.iter().any(|w| w.id == step) {
            return Err(format!("There is no step {step}"));
        }
        people.meet(who, optional(one, "account", step)?);
        if done.insert(step.to_string(), who.to_string()).is_some() {
            return Err(format!("{step} is listed as done twice"));
        }
    }
    let mut skipped = BTreeSet::new();
    for one in list(case, "skipped")? {
        let step = one.as_str().ok_or("`skipped` has to name steps")?;
        if !work.iter().any(|w| w.id == step) {
            return Err(format!("There is no step {step}"));
        }
        if done.contains_key(step) {
            return Err(format!("{step} is listed as done and as skipped"));
        }
        skipped.insert(step.to_string());
    }
    // What checks a step that does not happen does not happen either.
    while let Some(w) = work.iter().find(|w| {
        !skipped.contains(&w.id) && w.reviews.as_ref().is_some_and(|r| skipped.contains(r))
    }) {
        if done.contains_key(&w.id) {
            return Err(format!("{} is done, and what it checks was skipped", w.id));
        }
        skipped.insert(w.id.clone());
    }
    work.retain(|w| !skipped.contains(&w.id));

    let mut held = Vec::new();
    // For each role, those that stand for it now: itself while it has something left to do, and every step done for it.
    let mut stands: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for w in work.iter_mut() {
        let role = w.performed_by.clone().unwrap_or_default();
        let now = match done.get(&w.id) {
            None => role.clone(),
            Some(who) => {
                let own = format!("whoever did {}", w.id);
                held.push((own.clone(), who.clone()));
                w.performed_by = Some(own.clone());
                w.when = None; // It happened.
                w.requires_person = false; // Whether it was one was settled then.
                own
            }
        };
        let all = stands.entry(role).or_default();
        if !all.contains(&now) {
            all.push(now);
        }
    }
    *apart = apart
        .iter()
        .flat_map(|(a, b)| {
            let (a, b) = (stands.get(a), stands.get(b));
            let (a, b) = (a.into_iter().flatten(), b.into_iter().flatten());
            a.flat_map(move |a| b.clone().map(move |b| (a.clone(), b.clone())))
        })
        .collect();
    Ok(held)
}

/// Whether the work of `institution` can be given out. `asked` may name `holders` (role to a list of `participant`, `substrate`
/// and, for somebody who signs in, `account`), which then stand in the place of the actors of the model, and a `case` with the
/// steps that are `done`, each with its `participant`, and those `skipped`.
pub fn answer(institution: &Value, asked: &Value) -> Result<Value, String> {
    only(asked, &["holders", "case"], "The question")?;
    let mut work = read_work(institution)?;
    let names = list(institution, "roles")?;
    let names: Vec<&str> = names
        .iter()
        .map(|r| text(r, "name", "A role"))
        .collect::<Result<_, _>>()?;
    let roles: BTreeSet<&str> = names.into_iter().collect();
    let mut apart = Vec::new();
    for policy in list(institution, "policies")? {
        match &policy["separates"] {
            Value::Null => {}
            Value::Array(pair) => match &pair[..] {
                [Value::String(a), Value::String(b)] => apart.push((a.clone(), b.clone())),
                _ => return Err("`separates` has to name two roles".into()),
            },
            _ => return Err("`separates` has to name two roles".into()),
        }
    }
    let mut people = People::default();
    let entries = match &asked["holders"] {
        Value::Null => list(institution, "actors")?
            .iter()
            .map(|a| {
                let entry = Entry::read(|f| a.get(f), a["id"].as_str().unwrap_or_default());
                if let Field::Said(who) = &entry.who {
                    people.meet(who, None);
                }
                entry
            })
            .collect(),
        holders => read_holders(holders, &roles, &mut people)?,
    };
    let held = match &asked["case"] {
        Value::Null => Vec::new(),
        case => in_case(case, &mut work, &mut apart, &mut people)?,
    };
    if let Some((own, _)) = held.iter().find(|(own, _)| roles.contains(own.as_str())) {
        return Err(format!("No role may be called {own}"));
    }
    let person_only = person_only(&work);
    // Only now is it known who is who: a later line may have shown that two names are one.
    let mut doers = doers(entries, &roles, &person_only);
    if let Some(doers) = &mut doers {
        for who in doers.values_mut() {
            *who = who.iter().map(|w| people.of(w)).collect();
        }
        doers.extend(
            held.iter()
                .map(|(own, who)| (own.clone(), BTreeSet::from([people.of(who)]))),
        );
    }
    let blocked = list(institution, "gaps")?
        .iter()
        .filter(|g| g["blocks"] == true)
        .map(|g| g["code"].as_str().unwrap_or("an unnamed gap").to_string())
        .filter(|code| !DECIDED_HERE.contains(&code.as_str()))
        .collect();
    let question = Question {
        work,
        apart,
        doers,
        blocked,
    };
    let answer = assess(&question);
    Ok(written(&question, &answer, institution, &held))
}

fn written(
    question: &Question,
    answer: &Answer,
    institution: &Value,
    held: &[(String, String)],
) -> Value {
    let role = |step: &str| {
        question
            .work
            .iter()
            .find(|w| w.id == step)?
            .performed_by
            .as_deref()
    };
    let done = |role: Option<&str>| held.iter().any(|(own, _)| Some(own.as_str()) == role);
    json!({
        "schema_version": ANSWER_SCHEMA,
        "world_ref": institution["world_ref"],
        "verdict": answer.verdict.key(),
        "checks": answer.checks.iter().map(|c| json!({
            "step": c.step,
            "role": role(&c.step).filter(|r| !done(Some(*r))),
            "done": done(role(&c.step)),
            "apart_from": c.apart_from,
            "verdict": c.verdict.key(),
            "because": c.because,
            "may": c.may,
        })).collect::<Vec<_>>(),
        "faults": answer.faults.iter().map(|f| json!({
            "code": f.code, "element": f.element, "meaning": f.meaning,
        })).collect::<Vec<_>>(),
        "staffing": answer.staffing.as_ref().filter(|_| answer.verdict == Verdict::Holds).map(|s| {
            s.iter().filter(|(r, _)| !done(Some(r.as_str()))).collect::<BTreeMap<_, _>>()
        }),
    })
}
