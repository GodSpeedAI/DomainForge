//! Can this work be given out at all? Nobody checks or settles what they worked on, so some roles need different people. Whether
//! that can be met is decided here, without asking anybody and without a model guessing.
//!
//! This is the one place for the rule. Whoever wants to know asks it a [`Question`]: the projection and the verification contract
//! for a model ([`crate::projection::institution`]), and a runtime for an organization and its cases as they stand ([`question`]).
//!
//! The rule: a settlement is kept apart from every `work` step, a review from the
//! step it reviews, and a `separates:A|B` rule keeps its two roles apart. One role is held by one doer at a time.
//!
//! Three answers, and never a guess. Nothing firm is ever drawn from something unclear:
//! - While anything else blocks the model, every answer is `Open`. What blocks it may be the very thing that decides, and no list
//!   of the gaps that matter here has to be kept.
//! - Who does what is known whole or not at all ([`Question::doers`]). One entry that cannot be read for certain leaves every answer
//!   that depends on people `Open`.
//!
//! `no_firm_answer_changes_when_the_unclear_is_filled_in` tests this by filling in every unclear spot in every way.

pub mod question;

use crate::projection::institution::readable_condition;
use std::collections::{BTreeMap, BTreeSet};

/// All the work that may be spent on one model, and the largest one looked at. Beyond either the question is left open.
const BUDGET: usize = 2_000_000;
const MOST_STEPS: usize = 500;
/// More roles than this that are hard to fill together are not tried.
const MOST_TIED: usize = 1_000;
/// More conditions than this on one step are not compared.
const MOST_CONDITIONS: usize = 8;

/// What a step can be.
pub const KINDS: [&str; 5] = ["intake", "work", "review", "decision", "settlement"];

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
pub struct Check {
    pub step: String,
    /// The steps whose doer may not do this one.
    pub apart_from: Vec<String>,
    pub verdict: Verdict,
    pub because: String,
    /// Who can do it so that all the other roles can still be filled. Only where it holds.
    pub may: Option<BTreeSet<String>>,
}

/// One step, as far as it matters who does it.
#[derive(Debug, Clone, Default)]
pub struct Work {
    pub id: String,
    pub performed_by: Option<String>,
    /// `work`, `review` or `settlement`.
    pub kind: String,
    pub reviews: Option<String>,
    pub when: Option<String>,
    pub requires_person: bool,
    /// Something about it could not be read, or is missing: it may be a check. Used only to list it as one.
    pub unclear: bool,
}

/// Who can do what each role does. One name is one doer. A role that is here with nobody has only others who cannot do it, for
/// one that needs a person; a role that is not here has nobody named yet.
pub type Doers = BTreeMap<String, BTreeSet<String>>;

impl Default for Answer {
    fn default() -> Self {
        Answer {
            verdict: Verdict::Open,
            checks: Vec::new(),
            faults: Vec::new(),
            staffing: None,
        }
    }
}

/// One doer has one name, however it is spelled.
pub fn one_name(who: &str) -> String {
    who.to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Debug, Clone, Default)]
pub struct Question {
    /// Conditions that are known to be met, because something that asks for them was done.
    pub settled: Vec<String>,
    pub work: Vec<Work>,
    /// Roles that need different people whatever they do.
    pub apart: Vec<(String, String)>,
    /// `None` where only one entry could not be read for certain: that one may be just who is missing.
    pub doers: Option<Doers>,
    /// The codes of everything that blocks the model already, except what this is to decide itself ([`DECIDED_HERE`]).
    pub blocked: BTreeSet<String>,
}

/// The gaps this answers. Everything else that blocks a model has to be settled first.
pub const DECIDED_HERE: [&str; 4] = [
    "SELF_REVIEW",
    "SETTLES_OWN_WORK",
    "NOT_ENOUGH_DIFFERENT_PEOPLE",
    "NO_PERSON_FOR_ROLE",
];

/// What no naming of people can repair, or only another naming.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault {
    pub code: &'static str,
    /// The step or the roles it is about.
    pub element: String,
    pub meaning: String,
}

#[derive(Debug, Clone)]
pub struct Answer {
    /// Of everything together: `Holds` only when each role can be filled and every check holds.
    pub verdict: Verdict,
    pub checks: Vec<Check>,
    pub faults: Vec<Fault>,
    /// One doer for each role that keeps everybody apart who has to be. Only where nothing is broken or open.
    pub staffing: Option<BTreeMap<String, String>>,
}

#[derive(Clone, Copy, PartialEq)]
enum Together {
    Yes,
    Never,
    Unknown,
}

type Edge = (String, String);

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
fn conditions<'a>(step: &'a Work, by_id: &BTreeMap<&str, &'a Work>) -> Option<BTreeSet<&'a str>> {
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

/// What is known of the facts of a case, by fact. Whatever is asked of a fact is asked together with this, in one place, so that no
/// pair of steps is ever looked at without what was done before.
struct Settled<'a> {
    facts: BTreeMap<&'a str, BTreeSet<(&'a str, &'a str)>>,
    /// Something was settled that cannot be read, and it may be about anything.
    unclear: bool,
}

impl<'a> Settled<'a> {
    fn new(all: &'a [String]) -> Self {
        let (mut facts, mut unclear) = (BTreeMap::new(), false);
        for one in all {
            match condition(one) {
                None => unclear = true,
                Some((fact, op, value)) => {
                    let of: &mut BTreeSet<_> = facts.entry(fact).or_default();
                    of.insert((op, value));
                    unclear |= of.len() > MOST_CONDITIONS;
                }
            }
        }
        Settled { facts, unclear }
    }
}

/// Whether two steps can both happen in one case, or still can after what was settled in it.
fn together(a: &Option<BTreeSet<&str>>, b: &Option<BTreeSet<&str>>, settled: &Settled) -> Together {
    let (Some(a), Some(b)) = (a, b) else {
        return Together::Unknown;
    };
    let mut facts: BTreeMap<&str, Vec<(&str, &str)>> = BTreeMap::new();
    for one in a.union(b) {
        let Some((fact, op, value)) = condition(one) else {
            return Together::Unknown;
        };
        facts.entry(fact).or_default().push((op, value));
    }
    if settled.unclear && !facts.is_empty() {
        return Together::Unknown;
    }
    for (fact, asked) in &mut facts {
        for known in settled.facts.get(fact).into_iter().flatten() {
            if !asked.contains(known) {
                asked.push(*known);
            }
        }
    }
    let mut answer = Together::Yes;
    for asked in facts.values().filter(|asked| asked.len() > 1) {
        let is: Vec<&str> = asked
            .iter()
            .filter(|(op, _)| *op == "=")
            .map(|(_, v)| *v)
            .collect();
        if is
            .iter()
            .enumerate()
            .any(|(n, v)| is[n + 1..].iter().any(|w| surely_differ(v, w)))
        {
            return Together::Never;
        }
        if !can_be(asked) {
            answer = Together::Unknown;
        }
    }
    answer
}

/// Whether one value of a fact surely meets all of these. Shown by finding one, so a `false` only says that none was found.
fn can_be(asked: &[(&str, &str)]) -> bool {
    let number = |x: &str| x.parse::<f64>().ok().filter(|n| n.is_finite());
    let numbers: Vec<f64> = asked.iter().filter_map(|(_, v)| number(v)).collect();
    let among = numbers.iter().flat_map(|a| {
        let between = numbers.iter().map(move |b| a / 2.0 + b / 2.0);
        between.chain([a - 1.0, a + 1.0])
    });
    let number_fits = |n: f64| {
        asked.iter().all(|(op, v)| {
            number(v).is_some_and(|v| match *op {
                "=" => n == v,
                "!=" => n != v,
                "<" => n < v,
                "<=" => n <= v,
                ">" => n > v,
                _ => n >= v,
            })
        })
    };
    let word_fits = |w: &str| {
        asked.iter().all(|(op, v)| match *op {
            "=" => w.eq_ignore_ascii_case(v),
            "!=" => surely_differ(w, v),
            _ => false,
        })
    };
    among.into_iter().any(number_fits)
        || asked.iter().any(|(_, v)| word_fits(v))
        || word_fits("something else")
}

/// One search over one model, with everything it costs counted.
struct Search<'a> {
    holders: &'a Doers,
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

    /// The fewest of these roles that cannot be filled together: without any one of them the others can. All of them when that
    /// costs too much to say.
    fn core(&mut self, group: &BTreeSet<String>, edges: &BTreeSet<Edge>) -> BTreeSet<String> {
        let mut core = group.clone();
        for role in group {
            if self.spend(edges.len()).is_none() {
                return core;
            }
            let mut fewer = core.clone();
            fewer.remove(role);
            let among: BTreeSet<Edge> = edges
                .iter()
                .filter(|(a, b)| fewer.contains(a) && fewer.contains(b))
                .cloned()
                .collect();
            match self.groups(&among) {
                None => return core,
                Some(g) if g.iter().any(|(_, fits)| *fits == Some(false)) => core = fewer,
                Some(_) => {}
            }
        }
        core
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
                    let fits = (g.len() <= MOST_TIED)
                        .then(|| self.place(&g, &near, &mut BTreeMap::new()))
                        .flatten();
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

/// One doer for each role, so that no edge joins one doer to itself. Roles that are hard to fill come first. What comes out was
/// checked against every edge; `None` where nothing was found within the budget, which says nothing about whether there is one.
fn staffing(
    holders: &Doers,
    edges: &BTreeSet<Edge>,
    left: &mut usize,
) -> Option<BTreeMap<String, String>> {
    let mut near: BTreeMap<&str, BTreeSet<&str>> = holders
        .keys()
        .map(|r| (r.as_str(), BTreeSet::new()))
        .collect();
    for (a, b) in edges {
        near.get_mut(a.as_str())?.insert(b);
        near.get_mut(b.as_str())?.insert(a);
    }
    // Whoever has more doers than neighbours can wait until those have somebody.
    let (mut open, mut later) = (near.clone(), Vec::new());
    while let Some(role) = open
        .iter()
        .find(|(r, n)| holders[**r].len() > n.len())
        .map(|(r, _)| *r)
    {
        *left = left.checked_sub(1 + open.len())?;
        open.remove(role);
        open.values_mut().for_each(|n| {
            n.remove(role);
        });
        later.push(role);
    }
    let order: Vec<&str> = open.keys().copied().collect();
    if order.len() > MOST_TIED {
        return None;
    }
    fn place<'a>(
        order: &[&'a str],
        near: &BTreeMap<&'a str, BTreeSet<&'a str>>,
        holders: &'a Doers,
        given: &mut BTreeMap<&'a str, &'a str>,
        left: &mut usize,
    ) -> Option<bool> {
        let Some((role, rest)) = order.split_first() else {
            return Some(true);
        };
        for who in &holders[*role] {
            *left = left.checked_sub(1 + near[role].len())?;
            if near[role]
                .iter()
                .any(|r| given.get(r) == Some(&who.as_str()))
            {
                continue;
            }
            given.insert(role, who);
            match place(rest, near, holders, given, left) {
                Some(false) => given.remove(role),
                done => return done,
            };
        }
        Some(false)
    }
    let mut given = BTreeMap::new();
    if place(&order, &near, holders, &mut given, left) != Some(true) {
        return None;
    }
    for role in later.into_iter().rev() {
        let taken: BTreeSet<&str> = near[role]
            .iter()
            .filter_map(|r| given.get(r).copied())
            .collect();
        *left = left.checked_sub(1 + taken.len())?;
        given.insert(
            role,
            holders[role].iter().find(|w| !taken.contains(w.as_str()))?,
        );
    }
    if edges
        .iter()
        .any(|(a, b)| given[a.as_str()] == given[b.as_str()])
    {
        return None;
    }
    Some(
        given
            .into_iter()
            .map(|(r, w)| (r.to_string(), w.to_string()))
            .collect(),
    )
}

/// How many of them are named, so that what is said about each check stays short however many there are.
const FEW: usize = 20;

/// Who can have `role` while every other role can still be filled. `staffing` is one way that works, so most answers need no search:
/// whoever none of its neighbours has there can simply take it.
fn may_have(
    role: &str,
    holders: &Doers,
    edges: &BTreeSet<Edge>,
    staffing: &BTreeMap<String, String>,
    left: &mut usize,
) -> Option<BTreeSet<String>> {
    *left = left.checked_sub(edges.len())?;
    let near: BTreeSet<&str> = edges
        .iter()
        .filter_map(|(a, b)| match (a == role, b == role) {
            (true, _) => Some(staffing.get(b)?.as_str()),
            (_, true) => Some(staffing.get(a)?.as_str()),
            _ => None,
        })
        .collect();
    let size: usize = holders.values().map(|h| 1 + h.len()).sum();
    let mut may = BTreeSet::new();
    for who in &holders[role] {
        *left = left.checked_sub(1)?;
        if near.contains(who.as_str()) {
            *left = left.checked_sub(size)?;
            let mut one = holders.clone();
            one.insert(role.to_string(), BTreeSet::from([who.clone()]));
            let mut search = Search {
                holders: &one,
                left: *left,
            };
            let groups = search.groups(edges);
            *left = search.left;
            let fits: Vec<bool> = groups?.into_iter().map(|(_, f)| f).collect::<Option<_>>()?;
            if fits.contains(&false) {
                continue;
            }
        }
        may.insert(who.clone());
    }
    Some(may)
}

pub fn assess(question: &Question) -> Answer {
    let steps = &question.work;
    let mut out = Answer::default();
    let checking = |s: &Work| s.kind == "settlement" || s.reviews.is_some() || s.unclear;
    let why = if !question.blocked.is_empty() {
        let codes: Vec<&str> = question.blocked.iter().map(String::as_str).collect();
        Some(format!(
            "the model has to be settled first: {}",
            codes.join(", ")
        ))
    } else if steps.len() > MOST_STEPS {
        Some(format!("there are more than {MOST_STEPS} steps"))
    } else {
        None
    };
    if let Some(because) = why {
        out.checks
            .extend(steps.iter().filter(|s| checking(s)).map(|s| Check {
                step: s.id.clone(),
                apart_from: Vec::new(),
                verdict: Verdict::Open,
                because: because.clone(),
                may: None,
            }));
        return out;
    }
    let known = question.doers.is_some();
    let nobody_known = Doers::new();
    let holders = question.doers.as_ref().unwrap_or(&nobody_known);
    let unfit = |role: &str| holders.get(role).is_some_and(BTreeSet::is_empty);
    for role in holders.keys().filter(|r| unfit(r)) {
        out.faults.push(Fault {
            code: "NO_PERSON_FOR_ROLE",
            element: role.clone(),
            meaning: format!(
                "{role} has a step that needs a person, and no person is named for it."
            ),
        });
    }
    let by_id: BTreeMap<&str, &Work> = steps.iter().map(|s| (s.id.as_str(), s)).collect();
    let when: BTreeMap<&str, Option<BTreeSet<&str>>> = steps
        .iter()
        .map(|s| (s.id.as_str(), conditions(s, &by_id)))
        .collect();
    let settled = Settled::new(&question.settled);
    let mut edges: BTreeSet<Edge> = question
        .apart
        .iter()
        .filter(|(a, b)| a != b)
        .map(|(a, b)| edge(a, b))
        .collect();

    // Two that may have to stay apart. They break nothing, and nothing holds that could not also keep them apart.
    let mut maybe: BTreeSet<Edge> = BTreeSet::new();

    // Each check with what it is kept apart from: always for a review, and for a settlement where both can happen in one case.
    let mut checks: Vec<(&Work, Vec<(&Work, Together)>)> = Vec::new();
    for check in steps {
        let work: Vec<_> = steps
            .iter()
            .filter(|w| w.id != check.id)
            .filter_map(|w| {
                if check.reviews.as_ref() == Some(&w.id) {
                    // Wherever the check happens, the work did. Its conditions may rule each other out, and then it never does.
                    let own = &when[check.id.as_str()];
                    Some((w, together(own, own, &settled)))
                        .filter(|(_, t)| {
                            *t != Together::Never || check.performed_by == w.performed_by
                        })
                        .map(|(w, t)| {
                            (
                                w,
                                if t == Together::Never {
                                    Together::Yes
                                } else {
                                    t
                                },
                            )
                        })
                } else if check.kind == "settlement" && w.kind == "work" {
                    Some((
                        w,
                        together(&when[check.id.as_str()], &when[w.id.as_str()], &settled),
                    ))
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
    let mut narrow = Search {
        holders,
        left: BUDGET,
    };
    for (group, fits) in groups.into_iter().flatten() {
        if fits == Some(false) {
            let core = narrow.core(&group, &edges);
            let roles = core.into_iter().collect::<Vec<_>>().join(", ");
            impossible.extend(group.iter().cloned());
            if group.iter().any(|r| unfit(r)) {
                continue; // It has its own gap, which names the one role to do something about.
            }
            out.faults.push(Fault {
                code: "NOT_ENOUGH_DIFFERENT_PEOPLE",
                element: roles.clone(),
                meaning: format!("Those named for {roles} cannot fill all of these roles: nobody checks or settles what they worked on, and roles kept apart need different people. Name somebody else for one of them."),
            });
        }
    }

    for (check, work) in checks {
        let same: Vec<&(&Work, Together)> = work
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
            out.faults.push(Fault {
                code: "SETTLES_OWN_WORK",
                element: check.id.clone(),
                meaning: format!("{role} does {} and would also settle it in {}, which no naming of people can repair. Give one of them to another role.", settled.join(", "), check.id),
            });
        }
        let around: BTreeSet<&str> = work
            .iter()
            .filter_map(|(w, _)| w.performed_by.as_deref())
            .chain(check.performed_by.as_deref())
            .collect();
        let own_unnamed = around
            .iter()
            .copied()
            .filter(|r| !holders.contains_key(*r) && !nobody.contains(r));
        let unnamed: BTreeSet<&str> = own_unnamed
            .chain(nobody.iter().copied().take(FEW))
            .collect();
        let (verdict, because) = if !own.is_empty() {
            (
                Verdict::Broken,
                format!("{role} does {} as well", own.join(", ")),
            )
        } else if unfit(role) {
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
                    "nobody is named yet for {}{}",
                    unnamed.into_iter().collect::<Vec<_>>().join(", "),
                    match nobody.len().saturating_sub(FEW) {
                        0 => String::new(),
                        more => format!(" and {more} more"),
                    }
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
        out.checks.push(Check {
            step: check.id.clone(),
            apart_from: work.iter().map(|(w, _)| w.id.clone()).collect(),
            verdict,
            because,
            may: None,
        });
    }
    if !out.faults.is_empty() || out.checks.iter().any(|c| c.verdict == Verdict::Broken) {
        out.verdict = Verdict::Broken;
    } else if out.checks.iter().all(|c| c.verdict == Verdict::Holds)
        && known
        && nobody.is_empty()
        && fits
        // Also where nothing has to be kept apart, somebody has to do it.
        && steps.iter().all(|s| {
            s.performed_by
                .as_ref()
                .is_some_and(|r| holders.get(r).is_some_and(|h| !h.is_empty()))
        })
    {
        out.verdict = Verdict::Holds;
        let all: BTreeSet<Edge> = edges.union(&maybe).cloned().collect();
        let mut left = BUDGET;
        out.staffing = staffing(holders, &all, &mut left);
        if let Some(staffing) = &out.staffing {
            let mut found: BTreeMap<&str, Option<BTreeSet<String>>> = BTreeMap::new();
            for check in &mut out.checks {
                let Some(role) = by_id[check.step.as_str()].performed_by.as_deref() else {
                    continue;
                };
                // `None`: too much to say who. That it holds stands all the same.
                check.may = found
                    .entry(role)
                    .or_insert_with(|| may_have(role, holders, &all, staffing, &mut left))
                    .clone();
            }
        }
    }
    out
}
