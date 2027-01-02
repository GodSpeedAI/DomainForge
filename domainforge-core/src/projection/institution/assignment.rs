//! Can this work be given out at all? Nobody checks or settles what they worked on, so some roles need different people. Whether
//! that can be met is decided here from the model alone, before anybody is asked to do anything.
//!
//! The rule is the one the runtime judges a finished case by: a settlement is kept apart from every `work` step, a review from the
//! step it reviews, and a `separates:A|B` rule keeps its two roles apart. One role is held by one doer at a time.
//!
//! Three answers, and never a guess. What the model leaves unclear is kept apart from what it says: `Broken` has to be true however
//! the unclear parts turn out, `Holds` has to be true from the clear parts alone, and everything else is `Open`. A model that is
//! blocked for any other reason holds nothing (`settle`), so the contract and the manifest cannot say different things.

use super::{readable_condition, separated, Step};
use crate::graph::Graph;
use crate::primitives::Instance;
use std::collections::{BTreeMap, BTreeSet};

/// All the work that may be spent on one model, and the largest one looked at. Beyond either the question is left open.
const BUDGET: usize = 2_000_000;
const MOST_STEPS: usize = 500;
/// More conditions than this on one step are not compared.
const MOST_CONDITIONS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Holds,
    Broken,
    Open,
}

impl Verdict {
    pub fn key(self) -> &'static str {
        match self {
            Verdict::Holds => "holds",
            Verdict::Broken => "broken",
            Verdict::Open => "open",
        }
    }
}

/// One step that checks or settles, and whether somebody without a hand in that work can do it.
#[derive(Debug, Clone)]
pub struct AssignmentCheck {
    pub step: String,
    pub namespace: String,
    /// The steps whose doer may not do this one.
    pub apart_from: Vec<String>,
    pub verdict: Verdict,
    pub because: String,
}

/// What no naming of people can repair, or only another naming: code, element, meaning.
pub(super) type Fault = (&'static str, String, String);

#[derive(Default)]
pub(super) struct Assessment {
    pub checks: Vec<AssignmentCheck>,
    pub faults: Vec<Fault>,
}

#[derive(Clone, Copy, PartialEq)]
enum Together {
    Yes,
    Never,
    Unknown,
}

type Edge = (String, String);
type Holders = BTreeMap<String, BTreeSet<String>>;

fn edge(a: &str, b: &str) -> Edge {
    (a.min(b).to_string(), a.max(b).to_string())
}

/// `fact op value`, as `readable_condition` accepts it, with the value as EGM.md compares it.
fn condition(text: &str) -> Option<(&str, &str, &str)> {
    if !readable_condition(text) {
        return None;
    }
    ["!=", "<=", ">=", "=", "<", ">"].iter().find_map(|op| {
        let (fact, value) = text.split_once(op)?;
        let value = value.trim();
        let bare = ['"', '\'']
            .iter()
            .find_map(|q| value.strip_prefix(*q)?.strip_suffix(*q));
        Some((fact.trim(), *op, bare.unwrap_or(value).trim()))
    })
}

/// Whether no fact can meet both values. Numbers, yes and no, and letters beyond the plain ones have more than one spelling.
fn surely_differ(v: &str, w: &str) -> bool {
    let plain = |x: &str| {
        x.is_ascii()
            && x.parse::<f64>().is_err()
            && !["true", "false", "yes", "no"].contains(&x.to_ascii_lowercase().as_str())
    };
    plain(v) && plain(w) && !v.eq_ignore_ascii_case(w)
}

/// Everything that has to be so for a step to happen: its own condition, and those of what it reviews. `None`: not clear.
fn conditions<'a>(step: &'a Step, by_id: &BTreeMap<&str, &'a Step>) -> Option<BTreeSet<&'a str>> {
    let (mut all, mut seen, mut at) = (BTreeSet::new(), BTreeSet::new(), step);
    loop {
        if at.unclear || !seen.insert(&at.id) {
            return None;
        }
        all.extend(at.when.as_deref());
        if all.len() > MOST_CONDITIONS {
            return None;
        }
        match &at.reviews {
            None => return Some(all),
            Some(id) => at = by_id.get(id.as_str())?,
        }
    }
}

/// Whether two steps can both happen in one case.
fn together(a: &Option<BTreeSet<&str>>, b: &Option<BTreeSet<&str>>) -> Together {
    let (Some(a), Some(b)) = (a, b) else {
        return Together::Unknown;
    };
    let all: Vec<&str> = a.union(b).copied().collect();
    let mut answer = Together::Yes;
    for (n, one) in all.iter().enumerate() {
        let Some((f, p, v)) = condition(one) else {
            return Together::Unknown;
        };
        for other in &all[n + 1..] {
            let Some((g, q, w)) = condition(other) else {
                return Together::Unknown;
            };
            if f != g {
                continue;
            }
            if p == "=" && q == "=" && surely_differ(v, w) {
                return Together::Never;
            }
            answer = Together::Unknown;
        }
    }
    answer
}

/// The doers the model names for each role. Two entries with one `participant` are one doer.
#[derive(Default)]
struct Named {
    /// Said outright: who it is and, where a person is needed, that it is one.
    sure: Holders,
    /// The same and everybody who may turn out to fit.
    perhaps: Holders,
    /// Roles that need a person and have only others named for them.
    unfit: BTreeSet<String>,
}

/// What an actor says in one field. Only `Said` is ground for an answer; blank is as unclear as what is no text.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Field<'a> {
    Said(&'a str),
    Missing,
    Unclear,
}

/// The one reader of an actor's fields.
fn field<'a>(actor: &'a Instance, name: &str) -> Field<'a> {
    match actor.get_field(name).map(|v| v.as_str().map(str::trim)) {
        None => Field::Missing,
        Some(Some(text)) if !text.is_empty() => Field::Said(text),
        Some(_) => Field::Unclear,
    }
}

fn named(graph: &Graph, person_only: &BTreeSet<&str>) -> Named {
    let mut out = Named::default();
    for actor in graph.all_entity_instances() {
        if actor.entity_type() != "Actor" {
            continue;
        }
        let Field::Said(role) = field(actor, "role") else {
            continue;
        };
        let substrate = field(actor, "substrate");
        let needs_person = person_only.contains(role);
        // Only what is known to be something else is not a person.
        if needs_person && matches!(substrate, Field::Said("expert" | "program")) {
            out.unfit.insert(role.to_string());
            continue;
        }
        let who = match field(actor, "participant") {
            Field::Said(who) => Some(who),
            Field::Missing => Some(actor.name()),
            Field::Unclear => None,
        };
        // Somebody of whom it is not clear who it is may be anybody else, so they get a name nobody has.
        let name = who.map_or_else(
            || format!("\n{}", actor.name()),
            |w| {
                w.to_lowercase()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            },
        );
        if who.is_some() && (!needs_person || substrate == Field::Said("person")) {
            let sure = out.sure.entry(role.to_string()).or_default();
            sure.insert(name.clone());
        }
        let perhaps = out.perhaps.entry(role.to_string()).or_default();
        perhaps.insert(name);
    }
    let perhaps = &out.perhaps;
    out.unfit.retain(|role| !perhaps.contains_key(role));
    out
}

/// One search over one model, with everything it costs counted.
struct Search<'a> {
    holders: &'a Holders,
    left: usize,
}

impl Search<'_> {
    fn spend(&mut self, cost: usize) -> Option<()> {
        self.left = self.left.checked_sub(cost)?;
        Some(())
    }

    /// The roles that could not simply be filled last, with who each stays apart from. A role with more doers than neighbours can
    /// always be filled after them, so it never makes anything impossible.
    fn knot(&mut self, edges: &BTreeSet<Edge>) -> Option<BTreeMap<String, BTreeSet<String>>> {
        let mut near: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (a, b) in edges {
            self.spend(1)?;
            if self.holders.contains_key(a) && self.holders.contains_key(b) {
                near.entry(a.clone()).or_default().insert(b.clone());
                near.entry(b.clone()).or_default().insert(a.clone());
            }
        }
        let easy = |r: &str, n: &BTreeSet<String>| self.holders[r].len() > n.len();
        let mut next: Vec<String> = near
            .iter()
            .filter(|(r, n)| easy(r, n))
            .map(|(r, _)| r.clone())
            .collect();
        let mut cost = near.len();
        while let Some(role) = next.pop() {
            for other in near.remove(&role).unwrap_or_default() {
                cost += 1;
                if let Some(n) = near.get_mut(&other) {
                    n.remove(&role);
                    if self.holders[&other].len() == n.len() + 1 {
                        next.push(other);
                    }
                }
            }
        }
        self.spend(cost)?;
        Some(near)
    }

    /// Whether every named role can get a doer so that no edge joins one doer to itself. `None`: it costs too much to say.
    fn possible(&mut self, edges: &BTreeSet<Edge>) -> Option<bool> {
        let near = self.knot(edges)?;
        // What is not connected is tried by itself.
        let mut waiting: BTreeSet<&str> = near.keys().map(String::as_str).collect();
        let mut unsure = false;
        while let Some(first) = waiting.pop_first() {
            let (mut group, mut n) = (vec![first], 0);
            while n < group.len() {
                for other in &near[group[n]] {
                    if waiting.remove(other.as_str()) {
                        group.push(other);
                    }
                }
                n += 1;
            }
            match self.place(&group, &near, &mut BTreeMap::new()) {
                Some(false) => return Some(false),
                None => unsure = true,
                Some(true) => {}
            }
        }
        (!unsure).then_some(true)
    }

    fn place<'b>(
        &mut self,
        left: &[&'b str],
        near: &'b BTreeMap<String, BTreeSet<String>>,
        given: &mut BTreeMap<&'b str, String>,
    ) -> Option<bool> {
        let Some((role, rest)) = left.split_first() else {
            return Some(true);
        };
        let holders = self.holders;
        for who in &holders[*role] {
            self.spend(1 + near[*role].len())?;
            if near[*role]
                .iter()
                .any(|r| given.get(r.as_str()) == Some(who))
            {
                continue;
            }
            given.insert(role, who.clone());
            let fits = self.place(rest, near, given);
            given.remove(role);
            if fits != Some(false) {
                return fits;
            }
        }
        Some(false)
    }

    /// Edges that are enough to make it impossible, and whether each of them is known to be needed for that. Where the budget ran
    /// out it is not: some may have nothing to do with it.
    fn cause(&mut self, edges: &BTreeSet<Edge>) -> (BTreeSet<Edge>, bool) {
        let Some(near) = self.knot(edges) else {
            return (edges.clone(), false);
        };
        let mut core: BTreeSet<Edge> = edges
            .iter()
            .filter(|(a, b)| near.get(a).is_some_and(|n| n.contains(b)))
            .cloned()
            .collect();
        let mut proven = true;
        for e in core.clone() {
            core.remove(&e);
            let without = self.possible(&core);
            proven &= without.is_some();
            if without != Some(false) {
                core.insert(e);
            }
        }
        (core, proven)
    }
}

/// Nothing holds in a model that is blocked for another reason: what blocks it may be the very thing that decides.
pub(super) fn settle(checks: &mut [AssignmentCheck], blocking: &BTreeSet<&str>) {
    if blocking.is_empty() {
        return;
    }
    let codes = blocking.iter().copied().collect::<Vec<_>>().join(", ");
    for c in checks.iter_mut().filter(|c| c.verdict == Verdict::Holds) {
        c.verdict = Verdict::Open;
        c.because = format!("the model is not settled: {codes}");
    }
}

pub(super) fn assess(graph: &Graph, steps: &[Step]) -> Assessment {
    let mut out = Assessment::default();
    let person_only: BTreeSet<&str> = steps
        .iter()
        .filter(|s| s.requires_person && !s.unclear)
        .filter_map(|s| s.performed_by.as_deref())
        .collect();
    let Named {
        sure,
        perhaps,
        unfit,
    } = named(graph, &person_only);
    for role in &unfit {
        out.faults.push((
            "NO_PERSON_FOR_ROLE",
            role.clone(),
            format!("{role} has a step that needs a person, and no person is named for it."),
        ));
    }
    let checking = |s: &Step| s.kind == "settlement" || s.reviews.is_some() || s.unclear;
    if steps.len() > MOST_STEPS {
        out.checks.extend(
            steps
                .iter()
                .filter(|s| checking(s))
                .map(|s| AssignmentCheck {
                    step: s.id.clone(),
                    namespace: s.namespace.clone(),
                    apart_from: Vec::new(),
                    verdict: Verdict::Open,
                    because: format!("there are more than {MOST_STEPS} steps"),
                }),
        );
        return out;
    }
    let by_id: BTreeMap<&str, &Step> = steps.iter().map(|s| (s.id.as_str(), s)).collect();
    let when: BTreeMap<&str, Option<BTreeSet<&str>>> = steps
        .iter()
        .map(|s| (s.id.as_str(), conditions(s, &by_id)))
        .collect();
    let mut edges: BTreeSet<Edge> = graph
        .all_policies()
        .iter()
        .filter_map(|p| separated(&p.tags).ok().flatten())
        .filter(|(a, b)| a != b)
        .map(|(a, b)| edge(&a, &b))
        .collect();

    // Each check with what it is kept apart from: always for a review, and for a settlement where both can happen in one case.
    let mut checks: Vec<(&Step, Vec<(&Step, Together)>)> = Vec::new();
    for check in steps {
        let work: Vec<_> = steps
            .iter()
            .filter(|w| w.id != check.id)
            .filter_map(|w| {
                if check.unclear || w.unclear {
                    // Either may turn out to be a check, or work, or neither.
                    (checking(check) && (w.unclear || w.kind == "work"))
                        .then_some((w, Together::Unknown))
                } else if check.reviews.as_ref() == Some(&w.id) {
                    Some((w, Together::Yes))
                } else if check.kind == "settlement" && w.kind == "work" {
                    Some((w, together(&when[check.id.as_str()], &when[w.id.as_str()])))
                        .filter(|(_, t)| *t != Together::Never)
                } else {
                    None
                }
            })
            .collect();
        for (w, t) in &work {
            if let (Some(a), Some(b), Together::Yes) = (&check.performed_by, &w.performed_by, t) {
                if a != b {
                    edges.insert(edge(a, b));
                }
            }
        }
        if checking(check) {
            checks.push((check, work));
        }
    }

    // Impossible only if it stays so whoever the unclear ones are; possible only with those that are clear.
    let mut search = Search {
        holders: &perhaps,
        left: BUDGET,
    };
    let (core, proven) = if search.possible(&edges) == Some(false) {
        search.cause(&edges)
    } else {
        (BTreeSet::new(), true)
    };
    let fits = core.is_empty()
        && Search {
            holders: &sure,
            left: BUDGET,
        }
        .possible(&edges)
            == Some(true);
    if !core.is_empty() {
        let roles: BTreeSet<&str> = core
            .iter()
            .flat_map(|(a, b)| [a.as_str(), b.as_str()])
            .collect();
        let roles = roles.into_iter().collect::<Vec<_>>().join(", ");
        let some = if proven { "" } else { "some of " };
        out.faults.push((
            "NOT_ENOUGH_DIFFERENT_PEOPLE",
            roles.clone(),
            format!("Those named for {some}{roles} cannot fill these roles: nobody checks or settles what they worked on, and roles kept apart need different people. Name somebody else for one of them."),
        ));
    }

    for (check, work) in checks {
        let same: Vec<&(&Step, Together)> = work
            .iter()
            .filter(|(w, _)| check.performed_by.is_some() && w.performed_by == check.performed_by)
            .collect();
        let own: Vec<&str> = same
            .iter()
            .filter(|(_, t)| *t == Together::Yes)
            .map(|(w, _)| w.id.as_str())
            .collect();
        let role = check.performed_by.as_deref().unwrap_or_default();
        // A review of one's own step has a gap of its own already.
        let settled: Vec<&str> = own
            .iter()
            .copied()
            .filter(|w| check.reviews.as_deref() != Some(*w))
            .collect();
        if !settled.is_empty() {
            out.faults.push((
                "SETTLES_OWN_WORK",
                check.id.clone(),
                format!("{role} does {} and would also settle it in {}, which no naming of people can repair. Give one of them to another role.", settled.join(", "), check.id),
            ));
        }
        let around: BTreeSet<&str> = work
            .iter()
            .filter_map(|(w, _)| w.performed_by.as_deref())
            .chain(check.performed_by.as_deref())
            .collect();
        let broken_by_people = proven
            && work.iter().any(|(w, _)| {
                w.performed_by
                    .as_ref()
                    .is_some_and(|b| core.contains(&edge(role, b)))
            });
        let unnamed: Vec<&str> = around
            .iter()
            .copied()
            .filter(|r| !sure.contains_key(*r))
            .collect();
        let (verdict, because) = if !own.is_empty() {
            (
                Verdict::Broken,
                format!("{role} does {} as well", own.join(", ")),
            )
        } else if broken_by_people || (!check.unclear && unfit.contains(role)) {
            (
                Verdict::Broken,
                "nobody named for it can do it without a hand in that work".to_string(),
            )
        } else if check.performed_by.is_none() || work.iter().any(|(w, _)| w.performed_by.is_none())
        {
            (Verdict::Open, "a step has no role yet".to_string())
        } else if check.unclear {
            (
                Verdict::Open,
                "the step itself cannot be read for certain".to_string(),
            )
        } else if work.iter().any(|(_, t)| *t == Together::Unknown) {
            (
                Verdict::Open,
                "the conditions do not say whether both happen in one case".to_string(),
            )
        } else if !unnamed.is_empty() {
            (
                Verdict::Open,
                format!("nobody is named for certain yet for {}", unnamed.join(", ")),
            )
        } else if !fits {
            (
                Verdict::Open,
                "the other roles cannot be filled yet, or there are too many ways to try"
                    .to_string(),
            )
        } else {
            (
                Verdict::Holds,
                "those named can fill every role and stay apart".to_string(),
            )
        };
        out.checks.push(AssignmentCheck {
            step: check.id.clone(),
            namespace: check.namespace.clone(),
            apart_from: work.iter().map(|(w, _)| w.id.clone()).collect(),
            verdict,
            because,
        });
    }
    out
}
