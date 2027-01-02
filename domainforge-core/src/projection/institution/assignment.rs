//! Can this work be given out at all? Nobody checks or settles what they worked on, so some roles need different people. Whether
//! that can be met is decided here from the model alone, before anybody is asked to do anything.
//!
//! The rule is the one the runtime judges a finished case by: a settlement is kept apart from every `work` step, a review from the
//! step it reviews, and a `separates:A|B` rule keeps its two roles apart. One role is held by one doer at a time.
//!
//! Three answers, and never a guess. Nothing firm is ever drawn from something unclear:
//! - While anything else blocks the model, every answer is `Open`. What blocks it may be the very thing that decides, and no list
//!   of the gaps that matter here has to be kept.
//! - Who does what is read whole or not at all (`cast`). One entry that cannot be read for certain leaves every answer that
//!   depends on people `Open`.
//!
//! `no_firm_answer_changes_when_the_unclear_is_filled_in` tests this by filling in every unclear spot in every way.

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
        if !seen.insert(&at.id) {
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

/// Who the model names for each role. Two entries with one `participant` are one doer.
#[derive(Default)]
struct Cast {
    /// A role that needs a person and has only others named for it is here with nobody, which is not the same as not being here.
    holders: Holders,
}

impl Cast {
    fn unfit(&self, role: &str) -> bool {
        self.holders.get(role).is_some_and(BTreeSet::is_empty)
    }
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

/// Everybody the model names, or `None` if only one of the entries leaves open who it is, for which role, or whether it is a
/// person where one is needed: that one may be just who is missing.
fn cast(graph: &Graph, person_only: &BTreeSet<&str>) -> Option<Cast> {
    let roles = graph.all_roles();
    let roles: BTreeSet<&str> = roles.iter().map(|r| r.name()).collect();
    let mut out = Cast::default();
    for actor in graph.all_entity_instances() {
        if actor.entity_type() != "Actor" {
            continue;
        }
        let role = match field(actor, "role") {
            Field::Said(role) if roles.contains(role) => role,
            _ => return None,
        };
        let who = match field(actor, "participant") {
            Field::Said(who) => who,
            Field::Missing => actor.name(),
            Field::Unclear => return None,
        };
        let holders = out.holders.entry(role.to_string()).or_default();
        if person_only.contains(role) {
            match field(actor, "substrate") {
                Field::Said("person") => {}
                Field::Said("expert" | "program") => continue,
                _ => return None,
            }
        }
        let who = who.to_lowercase();
        holders.insert(who.split_whitespace().collect::<Vec<_>>().join(" "));
    }
    Some(out)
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

    /// The groups of roles that are tied together and not simply filled, smallest first, and whether each can be filled so that no
    /// edge joins one doer to itself. `None`: it costs too much to say.
    fn groups(&mut self, edges: &BTreeSet<Edge>) -> Option<Vec<(BTreeSet<String>, Option<bool>)>> {
        let near = self.knot(edges)?;
        let mut waiting: BTreeSet<&str> = near.keys().map(String::as_str).collect();
        let mut groups = Vec::new();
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
            groups.push(group);
        }
        groups.sort_by_key(Vec::len);
        Some(
            groups
                .into_iter()
                .map(|g| {
                    let fits = self.place(&g, &near, &mut BTreeMap::new());
                    (g.into_iter().map(String::from).collect(), fits)
                })
                .collect(),
        )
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
}

/// `blocked`: the codes of everything that blocks the model already, except what this is to decide itself.
pub(super) fn assess(graph: &Graph, steps: &[Step], blocked: &BTreeSet<&str>) -> Assessment {
    let mut out = Assessment::default();
    let checking = |s: &Step| s.kind == "settlement" || s.reviews.is_some() || s.unclear;
    let why = if !blocked.is_empty() {
        let codes = blocked.iter().copied().collect::<Vec<_>>().join(", ");
        Some(format!("the model has to be settled first: {codes}"))
    } else if steps.len() > MOST_STEPS {
        Some(format!("there are more than {MOST_STEPS} steps"))
    } else {
        None
    };
    if let Some(because) = why {
        let open = steps
            .iter()
            .filter(|s| checking(s))
            .map(|s| AssignmentCheck {
                step: s.id.clone(),
                namespace: s.namespace.clone(),
                apart_from: Vec::new(),
                verdict: Verdict::Open,
                because: because.clone(),
            });
        out.checks.extend(open);
        return out;
    }
    let person_only: BTreeSet<&str> = steps
        .iter()
        .filter(|s| s.requires_person)
        .filter_map(|s| s.performed_by.as_deref())
        .collect();
    let cast = cast(graph, &person_only);
    let known = cast.is_some();
    let cast = cast.unwrap_or_default();
    let holders = &cast.holders;
    for role in holders.keys().filter(|r| cast.unfit(r)) {
        out.faults.push((
            "NO_PERSON_FOR_ROLE",
            role.clone(),
            format!("{role} has a step that needs a person, and no person is named for it."),
        ));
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

    // Two that may have to stay apart. They break nothing, and nothing holds that could not also keep them apart.
    let mut maybe: BTreeSet<Edge> = BTreeSet::new();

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
                    Some((w, together(&when[check.id.as_str()], &when[w.id.as_str()])))
                        .filter(|(_, t)| *t != Together::Never)
                } else {
                    None
                }
            })
            .collect();
        for (w, t) in &work {
            if let (Some(a), Some(b)) = (&check.performed_by, &w.performed_by) {
                let into = match t {
                    Together::Yes if a != b => &mut edges,
                    Together::Yes => continue, // It has its own gap below.
                    _ => &mut maybe,
                };
                into.insert(edge(a, b));
            }
        }
        if checking(check) {
            checks.push((check, work));
        }
    }

    // One choice has to serve every case: a role has one holder in all of them, not one for each. So the edges of cases that exclude
    // each other count together, and whoever is named later for any role in them can undo what fits now.
    let nobody: BTreeSet<&str> = edges
        .union(&maybe)
        .flat_map(|(a, b)| [a.as_str(), b.as_str()])
        .filter(|r| !holders.contains_key(*r))
        .collect();

    // With nobody known for certain there is nobody to search among, and every role counts as not named.
    let search = |edges: &BTreeSet<Edge>| {
        Search {
            holders,
            left: BUDGET,
        }
        .groups(edges)
    };
    let groups = search(&edges);
    let fits = maybe.iter().all(|(a, b)| a != b)
        && search(&edges.union(&maybe).cloned().collect())
            .is_some_and(|all| all.iter().all(|(_, fits)| *fits == Some(true)));
    let mut impossible: BTreeSet<String> = BTreeSet::new();
    for (group, fits) in groups.into_iter().flatten() {
        if fits == Some(false) {
            let roles = group.iter().cloned().collect::<Vec<_>>().join(", ");
            impossible.extend(group.iter().cloned());
            if group.iter().any(|r| cast.unfit(r)) {
                continue; // It has its own gap, which names the one role to do something about.
            }
            out.faults.push((
                "NOT_ENOUGH_DIFFERENT_PEOPLE",
                roles.clone(),
                format!("Those named for {roles} cannot fill all of these roles: nobody checks or settles what they worked on, and roles kept apart need different people. Name somebody else for one of them."),
            ));
        }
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
        let unnamed: BTreeSet<&str> = around
            .iter()
            .copied()
            .filter(|r| !holders.contains_key(*r))
            .chain(nobody.iter().copied())
            .collect();
        let (verdict, because) = if !own.is_empty() {
            (
                Verdict::Broken,
                format!("{role} does {} as well", own.join(", ")),
            )
        } else if cast.unfit(role) {
            (
                Verdict::Broken,
                "it needs a person, and none is named for it".to_string(),
            )
        } else if impossible.contains(role) {
            (
                Verdict::Broken,
                "the people named cannot fill this role and those it is kept apart from"
                    .to_string(),
            )
        } else if check.performed_by.is_none() || work.iter().any(|(w, _)| w.performed_by.is_none())
        {
            (Verdict::Open, "a step has no role yet".to_string())
        } else if work.iter().any(|(_, t)| *t == Together::Unknown) {
            (
                Verdict::Open,
                "the conditions do not say whether both happen in one case".to_string(),
            )
        } else if !known {
            (
                Verdict::Open,
                "an entry about who does what cannot be read for certain".to_string(),
            )
        } else if !unnamed.is_empty() {
            (
                Verdict::Open,
                format!(
                    "nobody is named yet for {}",
                    unnamed.into_iter().collect::<Vec<_>>().join(", ")
                ),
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
