//! The question as a runtime asks it: an `institution.json`, who holds which role now, and what has happened in a case already.
//! JSON in, JSON out, and the same rule as for a model. `docs/reference/feasibility.md` describes both documents.

use super::{
    assess, conditions, one_name, readable_condition, together, Answer, Doers, Question, Settled,
    Together, Verdict, Work, DECIDED_HERE, KINDS, MOST_STEPS,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const ANSWER_SCHEMA: &str = "domainforge-feasibility/v1";
/// More pairs kept apart than this are not looked at.
const MOST_PAIRS: usize = 300_000;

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
    /// The same, and the next one who asks is there sooner.
    fn settle(&mut self, n: usize) -> usize {
        let (root, mut at) = (self.root(n), n);
        while let Err(other) = self.written[at] {
            if other != root {
                self.written[at] = Err(root);
            }
            at = other;
        }
        root
    }
    fn meet(&mut self, name: &str, account: Option<&str>) {
        // An account is taken as it is written: two that differ in their case are two.
        let keys = [
            Some(format!("name:{}", one_name(name))),
            account.map(|a| format!("account:{a}")),
        ];
        let mut is = None;
        for key in keys.into_iter().flatten() {
            let found = self.known.get(&key).copied().map(|n| self.settle(n));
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
    /// Once everybody is known, each name is one look away from who it is.
    fn close(&mut self) {
        for n in 0..self.written.len() {
            self.settle(n);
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
                unclear: !KINDS.contains(&kind),
            })
        })
        .collect()
}

/// Whatever the projection would have said of this document if it had made it. Nobody else may have looked at it, and a step that
/// names something that is not there would be kept apart from nothing.
fn sound(
    work: &[Work],
    roles: &BTreeSet<&str>,
    apart: &BTreeSet<(String, String)>,
) -> Result<(), String> {
    let by_id: BTreeMap<&str, &Work> = work.iter().map(|w| (w.id.as_str(), w)).collect();
    let known = |role: &str, of: &str| match roles.contains(role) {
        true => Ok(()),
        false => Err(format!("{of} names the role {role}, which does not exist")),
    };
    for w in work {
        let id = &w.id;
        if w.unclear {
            return Err(format!("{id} is a {}, which no step can be", w.kind));
        }
        if let Some(role) = &w.performed_by {
            known(role, id)?;
        }
        if w.when.as_deref().is_some_and(|c| !readable_condition(c)) {
            return Err(format!("The condition of {id} cannot be read"));
        }
        match &w.reviews {
            None if w.kind == "review" => {
                return Err(format!("{id} is a review and does not say of what"))
            }
            Some(r) if !by_id.contains_key(r.as_str()) => {
                return Err(format!("{id} reviews {r}, which does not exist"))
            }
            _ => {}
        }
    }
    // Following what is reviewed ends, or it goes round.
    let mut ends: BTreeSet<&str> = BTreeSet::new();
    for w in work {
        let (mut at, mut way) = (Some(w), BTreeSet::new());
        while let Some(step) = at.filter(|s| !ends.contains(s.id.as_str())) {
            if !way.insert(step.id.as_str()) {
                return Err(format!("{} reviews itself in the end", step.id));
            }
            at = step.reviews.as_deref().and_then(|r| by_id.get(r).copied());
        }
        ends.append(&mut way);
    }
    for (a, b) in apart {
        known(a, "A policy")?;
        known(b, "A policy")?;
        if a == b {
            return Err(format!("A policy keeps {a} apart from itself"));
        }
    }
    Ok(())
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

#[derive(Default)]
struct Case {
    /// The role that stands for each step that was done, and who did it.
    held: Vec<(String, String)>,
    /// The conditions of everything that was done.
    settled: Vec<String>,
    /// Steps of which what was done does not say whether they can still happen.
    unsure: BTreeSet<String>,
}

/// What has happened in a case. A step that was done has its doer for good: it gets a role of its own that only this one can hold,
/// so the rule needs to know nothing about cases. Steps that will not happen are left out, with every check of them: those that were
/// skipped, and those whose condition a step that was done rules out. Also says which of those left may turn out not to happen.
fn in_case(
    case: &Value,
    work: &mut Vec<Work>,
    apart: &mut BTreeSet<(String, String)>,
    people: &mut People,
) -> Result<Case, String> {
    only(case, &["done", "skipped"], "`case`")?;
    let ids: BTreeSet<String> = work.iter().map(|w| w.id.clone()).collect();
    let mut done: BTreeMap<String, String> = BTreeMap::new();
    for one in list(case, "done")? {
        only(
            one,
            &["step", "participant", "account"],
            "A step that was done",
        )?;
        let step = text(one, "step", "A step that was done")?;
        let who = text(one, "participant", step)?;
        if !ids.contains(step) {
            return Err(format!("There is no step {step}"));
        }
        people.meet(who, optional(one, "account", step)?);
        if done.insert(step.to_string(), who.to_string()).is_some() {
            return Err(format!("{step} is listed as done twice"));
        }
    }
    let mut next = Vec::new();
    for one in list(case, "skipped")? {
        let step = one.as_str().ok_or("`skipped` has to name steps")?;
        if !ids.contains(step) {
            return Err(format!("There is no step {step}"));
        }
        if done.contains_key(step) {
            return Err(format!("{step} is listed as done and as skipped"));
        }
        next.push(step.to_string());
    }
    if work.len() > MOST_STEPS {
        return Ok(Case::default()); // Too many to answer for, and nothing will be.
    }
    // What checks a step that does not happen does not happen either.
    let mut skipped = BTreeSet::new();
    while let Some(step) = next.pop() {
        for w in work.iter().filter(|w| w.reviews.as_ref() == Some(&step)) {
            if done.contains_key(&w.id) {
                return Err(format!("{} is done, and what it checks was skipped", w.id));
            }
            if !skipped.contains(&w.id) {
                next.push(w.id.clone());
            }
        }
        skipped.insert(step);
    }
    // The facts of a case stay as they are, so what was done tells what they are.
    let (mut unsure, mut settled) = (BTreeSet::new(), BTreeSet::new());
    {
        let by_id: BTreeMap<&str, &Work> = work.iter().map(|w| (w.id.as_str(), w)).collect();
        let when: Vec<_> = work.iter().map(|w| (w, conditions(w, &by_id))).collect();
        let nothing = Settled::new(&[]);
        let of_done = || when.iter().filter(|(d, _)| done.contains_key(&d.id));
        for (n, (d, one)) in of_done().enumerate() {
            for (e, other) in of_done().skip(n) {
                if together(one, other, &nothing) == Together::Never {
                    return Err(format!(
                        "{} and {} are both done, and their conditions rule each other out",
                        d.id, e.id
                    ));
                }
            }
            match one {
                Some(all) => settled.extend(all.iter().map(|c| c.to_string())),
                None => {
                    settled.insert(String::new()); // It asks for something that is not clear.
                }
            }
        }
        let known: Vec<String> = settled.iter().cloned().collect();
        let known = Settled::new(&known);
        // With nothing done the question is the one about the model.
        let pending = when
            .iter()
            .filter(|(w, _)| !done.is_empty() && !done.contains_key(&w.id));
        for (w, own) in pending {
            match together(own, own, &known) {
                Together::Yes => {}
                Together::Unknown => drop(unsure.insert(w.id.clone())),
                Together::Never => drop(skipped.insert(w.id.clone())),
            }
        }
        // What was done happened, and so did everything it checks.
        for mut id in done.keys().map(String::as_str) {
            let mut seen = BTreeSet::new();
            while seen.insert(id) {
                unsure.remove(id);
                match by_id.get(id).and_then(|w| w.reviews.as_deref()) {
                    Some(checked) => id = checked,
                    None => break,
                }
            }
        }
    }
    work.retain(|w| !skipped.contains(&w.id));

    let mut held = Vec::new();
    // For each role, who stands for it besides whoever holds it now: everybody who did a step for it.
    let mut stands: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for w in work.iter_mut() {
        if let Some(who) = done.get(&w.id) {
            let own = format!("whoever did {}", w.id);
            held.push((own.clone(), who.clone()));
            w.when = None; // It is settled.
            w.requires_person = false; // Whether it was one was settled then.
            if let Some(role) = w.performed_by.replace(own.clone()) {
                stands.entry(role).or_default().push(own);
            }
        }
    }
    let nobody = Vec::new();
    let more: Vec<(String, String)> = apart
        .iter()
        .flat_map(|(a, b)| {
            let did_a = stands.get(a).unwrap_or(&nobody).iter().chain([a]);
            let did_b = stands.get(b).unwrap_or(&nobody).iter().chain([b]);
            did_a.flat_map(move |x| {
                let did_b = did_b.clone();
                did_b.map(move |y| (x.clone(), y.clone()))
            })
        })
        .take(MOST_PAIRS + 1)
        .collect();
    apart.extend(more);
    Ok(Case {
        held,
        settled: settled.into_iter().collect(),
        unsure,
    })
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
    let count = names.len();
    let roles: BTreeSet<&str> = names.into_iter().collect();
    if roles.len() < count {
        return Err("Two roles have one name".into());
    }
    let mut apart = BTreeSet::new();
    for policy in list(institution, "policies")? {
        match &policy["separates"] {
            Value::Null => {}
            Value::Array(pair) => match &pair[..] {
                [Value::String(a), Value::String(b)] => {
                    apart.insert((a.min(b).clone(), a.max(b).clone()));
                }
                _ => return Err("`separates` has to name two roles".into()),
            },
            _ => return Err("`separates` has to name two roles".into()),
        }
    }
    let mut blocked: BTreeSet<String> = list(institution, "gaps")?
        .iter()
        .filter(|g| g["blocks"] == true)
        .map(|g| g["code"].as_str().unwrap_or("an unnamed gap").to_string())
        .filter(|code| !DECIDED_HERE.contains(&code.as_str()))
        .collect();
    // A document that says itself what is wrong with it is open. One that does not, and is, cannot be read.
    if blocked.is_empty() {
        sound(&work, &roles, &apart)?;
    }
    let mut people = People::default();
    let entries: Vec<Entry> = match &asked["holders"] {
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
    let Case {
        held,
        settled,
        unsure,
    } = match &asked["case"] {
        Value::Null => Case::default(),
        case => in_case(case, &mut work, &mut apart, &mut people)?,
    };
    people.close();
    if apart.len() > MOST_PAIRS {
        blocked.insert("too many pairs kept apart".to_string());
    }
    if let Some((own, _)) = held.iter().find(|(own, _)| roles.contains(own.as_str())) {
        return Err(format!("No role may be called {own}"));
    }
    let apart: Vec<(String, String)> = apart.into_iter().collect();
    let ask = |work: Vec<Work>| {
        let person_only = person_only(&work);
        // Only now is it known who is who: a later line may have shown that two names are one.
        let mut doers = doers(entries.iter().cloned(), &roles, &person_only);
        if let Some(doers) = &mut doers {
            for who in doers.values_mut() {
                *who = who.iter().map(|w| people.of(w)).collect();
            }
            doers.extend(
                held.iter()
                    .map(|(own, who)| (own.clone(), BTreeSet::from([people.of(who)]))),
            );
        }
        Question {
            settled: settled.clone(),
            work,
            apart: apart.clone(),
            doers,
            blocked: blocked.clone(),
        }
    };
    let question = ask(work);
    let mut answer = assess(&question);
    if !unsure.is_empty() && answer.verdict != Verdict::Holds {
        let sure = question.work.iter().filter(|w| !unsure.contains(&w.id));
        answer = only_certain(answer, &assess(&ask(sure.cloned().collect())));
    }
    Ok(written(&question, &answer, institution, &held))
}

/// Every step only ever asks for more. So what holds with all that may happen holds, and what breaks without them is broken. Whatever
/// depends on a step that may not happen is open.
fn only_certain(mut all: Answer, sure: &Answer) -> Answer {
    let broken: BTreeSet<&str> = sure
        .checks
        .iter()
        .filter(|c| c.verdict == Verdict::Broken)
        .map(|c| c.step.as_str())
        .collect();
    for check in &mut all.checks {
        if check.verdict == Verdict::Broken && !broken.contains(check.step.as_str()) {
            check.verdict = Verdict::Open;
            check.because =
                "what was done does not say whether all the other steps can still happen".into();
        }
    }
    all.faults = sure.faults.clone();
    all.verdict = match sure.verdict {
        Verdict::Broken => Verdict::Broken,
        _ => Verdict::Open,
    };
    all
}

fn written(
    question: &Question,
    answer: &Answer,
    institution: &Value,
    held: &[(String, String)],
) -> Value {
    let roles: BTreeMap<&str, Option<&str>> = question
        .work
        .iter()
        .map(|w| (w.id.as_str(), w.performed_by.as_deref()))
        .collect();
    let role = |step: &str| roles.get(step).copied().flatten();
    let own: BTreeSet<&str> = held.iter().map(|(own, _)| own.as_str()).collect();
    let done = |role: Option<&str>| role.is_some_and(|r| own.contains(r));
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
