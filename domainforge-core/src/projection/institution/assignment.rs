//! Can this work be given out at all? Nobody checks or settles what they worked on, so some roles need different people. Whether
//! that can be met is decided here from the model alone, before anybody is asked to do anything.
//!
//! The rule is the one the runtime judges a finished case by: a settlement is kept apart from every `work` step, a review from the
//! step it reviews, and a `separates:A|B` rule keeps its two roles apart. One role is held by one doer at a time.
//!
//! Three answers, and never a guess: what cannot be decided here is `Open` and says what is missing.

use super::{separated, Step};
use crate::graph::Graph;
use std::collections::{BTreeMap, BTreeSet};

/// How many choices are tried before the question is left open.
const BUDGET: usize = 20_000;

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

/// `fact op value`, as `readable_condition` accepts it.
fn condition(text: &str) -> Option<(&str, &str, &str)> {
    ["!=", "<=", ">=", "=", "<", ">"].iter().find_map(|op| {
        let (fact, value) = text.split_once(op)?;
        Some((fact.trim(), *op, value.trim().trim_matches(['"', '\''])))
    })
}

/// Everything that has to be so for a step to happen: its own condition, and those of what it reviews.
fn conditions<'a>(step: &'a Step, steps: &'a [Step]) -> BTreeSet<&'a str> {
    let (mut all, mut seen, mut at) = (BTreeSet::new(), BTreeSet::new(), Some(step));
    while let Some(s) = at.filter(|s| seen.insert(&s.id)) {
        all.extend(s.when.as_deref());
        at = s
            .reviews
            .as_ref()
            .and_then(|id| steps.iter().find(|o| o.id == *id));
    }
    all
}

/// Whether two steps can both happen in one case.
fn together(a: &Step, b: &Step, steps: &[Step]) -> Together {
    let mut all: Vec<&str> = conditions(a, steps).into_iter().collect();
    all.extend(conditions(b, steps));
    all.sort_unstable();
    all.dedup();
    let mut answer = Together::Yes;
    for (n, one) in all.iter().enumerate() {
        for other in &all[n + 1..] {
            let (Some((f, p, v)), Some((g, q, w))) = (condition(one), condition(other)) else {
                answer = Together::Unknown;
                continue;
            };
            if f != g {
                continue;
            }
            // Two numbers can be one value written twice, and capitals may not count, so only plain differing words are sure to differ.
            let differ = !v.eq_ignore_ascii_case(w)
                && (v.parse::<f64>().is_err() || w.parse::<f64>().is_err());
            if (p == "=" && q == "=" && differ)
                || (v == w && matches!((p, q), ("=", "!=") | ("!=", "=")))
            {
                return Together::Never;
            }
            answer = Together::Unknown;
        }
    }
    answer
}

/// The doers the model names for each role. Two entries with one `participant` are one doer.
fn named(graph: &Graph, person_only: &BTreeSet<&str>) -> (Holders, BTreeSet<String>) {
    let (mut holders, mut unfit) = (Holders::new(), BTreeSet::new());
    for actor in graph.all_entity_instances() {
        let word = |key: &str| actor.get_field(key).and_then(|v| v.as_str());
        let Some(role) = word("role").filter(|_| actor.entity_type() == "Actor") else {
            continue;
        };
        if person_only.contains(role) && word("substrate").is_some_and(|s| s != "person") {
            unfit.insert(role.to_string());
            continue;
        }
        let who = word("participant").unwrap_or(actor.name()).to_lowercase();
        let who = who.split_whitespace().collect::<Vec<_>>().join(" ");
        holders.entry(role.to_string()).or_default().insert(who);
    }
    unfit.retain(|role| !holders.contains_key(role));
    (holders, unfit)
}

/// Whether every named role can get a doer so that no edge joins one doer to itself. `None`: too many choices to try.
fn possible(holders: &Holders, edges: &BTreeSet<Edge>) -> Option<bool> {
    let mut roles: Vec<&String> = holders
        .keys()
        .filter(|r| edges.iter().any(|(a, b)| a == *r || b == *r))
        .collect();
    roles.sort_by_key(|r| holders[*r].len());
    fn place<'a>(
        left: &[&'a String],
        given: &mut BTreeMap<&'a str, &'a str>,
        holders: &'a Holders,
        edges: &BTreeSet<Edge>,
        tries: &mut usize,
    ) -> Option<bool> {
        let Some((role, rest)) = left.split_first() else {
            return Some(true);
        };
        for who in &holders[*role] {
            *tries += 1;
            if *tries > BUDGET {
                return None;
            }
            let taken = given
                .iter()
                .any(|(r, w)| *w == who.as_str() && edges.contains(&edge(r, role)));
            if taken {
                continue;
            }
            given.insert(role, who);
            let fits = place(rest, given, holders, edges, tries);
            given.remove(role.as_str());
            if fits != Some(false) {
                return fits;
            }
        }
        Some(false)
    }
    place(&roles, &mut BTreeMap::new(), holders, edges, &mut 0)
}

/// Which of the edges are enough to make it impossible.
fn cause(holders: &Holders, edges: &BTreeSet<Edge>) -> BTreeSet<Edge> {
    let mut core = edges.clone();
    for e in edges {
        core.remove(e);
        if possible(holders, &core) != Some(false) {
            core.insert(e.clone());
        }
    }
    core
}

pub(super) fn assess(graph: &Graph, steps: &[Step]) -> Assessment {
    let mut out = Assessment::default();
    let person_only: BTreeSet<&str> = steps
        .iter()
        .filter(|s| s.requires_person)
        .filter_map(|s| s.performed_by.as_deref())
        .collect();
    let (holders, unfit) = named(graph, &person_only);
    for role in &unfit {
        out.faults.push((
            "NO_PERSON_FOR_ROLE",
            role.clone(),
            format!("{role} has a step that needs a person, and no person is named for it."),
        ));
    }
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
                if check.reviews.as_ref() == Some(&w.id) {
                    Some((w, Together::Yes))
                } else if check.kind == "settlement" && w.kind == "work" {
                    Some((w, together(check, w, steps))).filter(|(_, t)| *t != Together::Never)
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
        if check.kind == "settlement" || check.reviews.is_some() {
            checks.push((check, work));
        }
    }

    let fits = possible(&holders, &edges);
    let core = if fits == Some(false) {
        cause(&holders, &edges)
    } else {
        BTreeSet::new()
    };
    if !core.is_empty() {
        let roles: BTreeSet<&str> = core
            .iter()
            .flat_map(|(a, b)| [a.as_str(), b.as_str()])
            .collect();
        let roles = roles.into_iter().collect::<Vec<_>>().join(", ");
        out.faults.push((
            "NOT_ENOUGH_DIFFERENT_PEOPLE",
            roles.clone(),
            format!("Those named for {roles} cannot fill these roles: nobody checks or settles what they worked on, and roles kept apart need different people. Name somebody else for one of them."),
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
        let broken_by_people = work.iter().any(|(w, _)| {
            w.performed_by
                .as_ref()
                .is_some_and(|b| core.contains(&edge(role, b)))
        });
        let unnamed: Vec<&str> = around
            .iter()
            .copied()
            .filter(|r| !holders.contains_key(*r))
            .collect();
        let (verdict, because) = if !own.is_empty() {
            (
                Verdict::Broken,
                format!("{role} does {} as well", own.join(", ")),
            )
        } else if broken_by_people || (!work.is_empty() && unfit.contains(role)) {
            (
                Verdict::Broken,
                "nobody named for it is without a hand in that work".to_string(),
            )
        } else if check.performed_by.is_none() || work.iter().any(|(w, _)| w.performed_by.is_none())
        {
            (Verdict::Open, "a step has no role yet".to_string())
        } else if work.is_empty() {
            (
                Verdict::Holds,
                "there is no work it has to be kept apart from".to_string(),
            )
        } else if work.iter().any(|(_, t)| *t == Together::Unknown) {
            (
                Verdict::Open,
                "the conditions do not say whether both happen in one case".to_string(),
            )
        } else if !unnamed.is_empty() {
            (
                Verdict::Open,
                format!("nobody is named yet for {}", unnamed.join(", ")),
            )
        } else if fits != Some(true) {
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
