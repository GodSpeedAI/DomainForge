//! One rule, asked in two ways: for a model, and for an organization and its cases as they stand.
use domainforge_core::feasibility::question::answer;
use domainforge_core::projection::institution::{
    assignment_checks, project_institution_in_memory, INSTITUTION_FILE,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const ROLES: [&str; 4] = ["A", "B", "C", "D"];
const PEOPLE: [&str; 4] = ["Ann", "Bo", "Cy", "Di"];

/// The same numbers every time.
struct Dice(u64);
impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % n
    }
}

/// Steps as (id, role, kind, what it reviews), and pairs kept apart.
fn institution(steps: &[(String, &str, &str, Option<String>)], apart: &[(&str, &str)]) -> Value {
    json!({
        "world_ref": "world:org@sha256:0",
        "roles": ROLES.map(|r| json!({"name": r})),
        "interactions": steps.iter().map(|(id, role, kind, reviews)| json!({
            "id": id, "performed_by": role, "kind": kind, "reviews": reviews, "when": null, "requires_person": false,
        })).collect::<Vec<_>>(),
        "policies": apart.iter().map(|(a, b)| json!({"separates": [a, b]})).collect::<Vec<_>>(),
        "actors": [], "gaps": [],
    })
}
fn held(holders: &BTreeMap<&str, Vec<&str>>) -> Value {
    json!(holders
        .iter()
        .map(|(role, all)| (
            role.to_string(),
            all.iter()
                .map(|w| json!({"participant": w, "substrate": "person"}))
                .collect::<Vec<_>>()
        ))
        .collect::<BTreeMap<_, _>>())
}
fn check<'a>(answer: &'a Value, step: &str) -> &'a Value {
    let mut all = answer["checks"].as_array().unwrap().iter();
    all.find(|c| c["step"] == step).unwrap()
}

/// make (A), look (B, reviews make), close (C, settles).
fn office() -> Value {
    institution(
        &[
            ("make".into(), "A", "work", None),
            ("look".into(), "B", "review", Some("make".into())),
            ("close".into(), "C", "settlement", None),
        ],
        &[],
    )
}
fn one_each(a: &'static str, b: &'static str, c: &'static str) -> Value {
    held(&BTreeMap::from([
        ("A", vec![a]),
        ("B", vec![b]),
        ("C", vec![c]),
    ]))
}

/// What a case can be like: its risk, its level and whether it is urgent. Nothing else decides what happens.
type Facts = (&'static str, f64, bool);
type Condition = (&'static str, fn(&Facts) -> bool);
/// Of the first three it can always be told which exclude each other. Of the others only that they may.
const CONDITIONS: [Condition; 12] = [
    ("risk = low", |f| f.0 == "low"),
    ("risk = mid", |f| f.0 == "mid"),
    ("risk = high", |f| f.0 == "high"),
    ("risk != high", |f| f.0 != "high"),
    ("urgent = true", |f| f.2),
    ("urgent = false", |f| !f.2),
    ("level = 1", |f| f.1 == 1.0),
    ("level = 2", |f| f.1 == 2.0),
    ("level != 2", |f| f.1 != 2.0),
    ("level < 5", |f| f.1 < 5.0),
    ("level >= 5", |f| f.1 >= 5.0),
    ("level > 10", |f| f.1 > 10.0),
];

#[test]
fn the_answer_for_a_case_is_the_same_as_trying_every_way() {
    let mut dice = Dice(7);
    let mut seen = BTreeMap::new();
    let mut worlds: Vec<Facts> = Vec::new();
    for risk in ["low", "mid", "high", "other"] {
        for level in [1.0, 2.0, 3.0, 5.0, 11.0] {
            worlds.extend([(risk, level, true), (risk, level, false)]);
        }
    }
    for round in 0..24_000 {
        // Every other round has only conditions that can be told apart, and there the answer has to be exact.
        let exact = round % 2 == 0;
        let conditions = if exact {
            &CONDITIONS[..3]
        } else {
            &CONDITIONS[..]
        };
        struct Step {
            id: String,
            role: usize,
            kind: &'static str,
            reviews: Option<usize>,
            when: Option<Condition>,
            person: bool,
        }
        let mut steps: Vec<Step> = Vec::new();
        for n in 0..1 + dice.roll(5) {
            let kind = ["work", "review", "settlement", "work", "intake", "decision"][dice.roll(6)];
            let kind = if kind == "review" && n == 0 {
                "work"
            } else {
                kind
            };
            steps.push(Step {
                id: format!("s{n}"),
                role: dice.roll(4),
                kind,
                reviews: (kind == "review").then(|| dice.roll(n.max(1))),
                when: (dice.roll(5) < if exact { 2 } else { 3 })
                    .then(|| conditions[dice.roll(conditions.len())]),
                person: dice.roll(6) == 0,
            });
        }
        let mut apart = Vec::new();
        for _ in 0..dice.roll(3) {
            let a = dice.roll(4);
            apart.push((a, (a + 1 + dice.roll(3)) % 4));
        }
        // Nobody may be named for a role, whether or not it has something to do.
        let holders: Vec<BTreeMap<&str, &str>> = ROLES
            .iter()
            .map(|_| {
                let count = [0, 1, 1, 2, 2, 3, 3, 4][dice.roll(8)];
                (0..count)
                    .map(|_| {
                        (
                            PEOPLE[dice.roll(4)],
                            ["person", "person", "expert"][dice.roll(3)],
                        )
                    })
                    .collect()
            })
            .collect();
        let mut done: BTreeMap<usize, &str> = BTreeMap::new();
        let mut skipped: BTreeSet<usize> = BTreeSet::new();
        for n in 0..steps.len() {
            match dice.roll(6) {
                0 | 1 => drop(done.insert(n, PEOPLE[dice.roll(4)])),
                2 => drop(skipped.insert(n)),
                _ => {}
            }
        }
        let asked = |case: bool| {
            let mut all = json!({"holders": ROLES.iter().zip(&holders).map(|(r, h)| (r.to_string(), h.iter().map(|(p, s)|
                json!({"participant": p, "substrate": s})).collect::<Vec<_>>())).collect::<BTreeMap<_, _>>()});
            if case {
                all["case"] = json!({
                    "done": done.iter().map(|(n, w)| json!({"step": steps[*n].id, "participant": w})).collect::<Vec<_>>(),
                    "skipped": skipped.iter().map(|n| &steps[*n].id).collect::<Vec<_>>(),
                });
            }
            all
        };
        let model = json!({
            "world_ref": "world:org@sha256:0",
            "roles": ROLES.map(|r| json!({"name": r})),
            "interactions": steps.iter().map(|s| json!({
                "id": s.id, "performed_by": ROLES[s.role], "kind": s.kind, "reviews": s.reviews.map(|r| &steps[r].id),
                "when": s.when.map(|w| w.0), "requires_person": s.person,
            })).collect::<Vec<_>>(),
            "policies": apart.iter().map(|(a, b)| json!({"separates": [ROLES[*a], ROLES[*b]]})).collect::<Vec<_>>(),
            "actors": [], "gaps": [],
        });

        // What happens in a case of each kind: a step whose condition is met, whose work is checked only if it happened.
        let happens = |n: usize, facts: &Facts| {
            let mut at = n;
            loop {
                if steps[at].when.is_some_and(|w| !w.1(facts)) || skipped.contains(&at) {
                    return false;
                }
                match steps[at].reviews {
                    Some(r) => at = r,
                    None => return true,
                }
            }
        };
        let can: Vec<&Facts> = worlds
            .iter()
            .filter(|r| done.keys().all(|n| happens(*n, r)))
            .collect();
        let said = match answer(&model, &asked(true)) {
            Err(why) => {
                assert!(can.is_empty(), "{why}\n{model}\n{}", asked(true));
                *seen.entry("refused").or_insert(0) += 1;
                continue;
            }
            Ok(said) => said,
        };
        let show = || format!("{model}\n{}\n{said}", asked(true));
        if can.is_empty() {
            assert!(!exact, "{}", show()); // Else it may not be seen that this cannot have been.
            continue;
        }
        // With nothing done every step of the model counts, also one that never happens.
        let there: Vec<usize> = (0..steps.len())
            .filter(|n| {
                let gone = {
                    let mut at = Some(*n);
                    std::iter::from_fn(|| {
                        let here = at?;
                        at = steps[here].reviews;
                        Some(here)
                    })
                    .any(|m| skipped.contains(&m))
                };
                !gone && (done.is_empty() || can.iter().any(|r| happens(*n, r)))
            })
            .collect();
        let both = |a: usize, b: usize| can.iter().any(|r| happens(a, r) && happens(b, r));
        // Steps that one doer may not do both of.
        let mut kept: Vec<(usize, usize)> = Vec::new();
        for c in &there {
            for w in &there {
                let (x, y) = (&steps[*c], &steps[*w]);
                if c != w
                    && (x.reviews == Some(*w) && (both(*c, *w) || x.role == y.role)
                        || x.kind == "settlement" && y.kind == "work" && both(*c, *w))
                {
                    kept.push((*c, *w));
                }
            }
        }
        // One role that does and settles is a fault of the model, and no naming helps.
        let own = kept.iter().any(|(c, w)| {
            steps[*c].role == steps[*w].role && !done.contains_key(c) && !done.contains_key(w)
        });
        let needs_person = |r: usize| {
            there
                .iter()
                .any(|n| steps[*n].role == r && steps[*n].person && !done.contains_key(n))
        };
        // Whoever is not named yet may be anybody, so it can be somebody new.
        let choice: Vec<Vec<String>> = (0..4)
            .map(|r| match holders[r].is_empty() {
                true => vec![format!("new {r}")],
                false => holders[r]
                    .iter()
                    .filter(|(_, s)| !needs_person(r) || **s == "person")
                    .map(|(p, _)| p.to_string())
                    .collect(),
            })
            .collect();
        let ways: Vec<Vec<&str>> = choice.iter().fold(vec![vec![]], |all, c| {
            all.iter()
                .flat_map(|w: &Vec<&str>| {
                    c.iter()
                        .map(move |p| [w.clone(), vec![p.as_str()]].concat())
                })
                .collect()
        });
        // For a role that is kept apart, everybody who did something for it stands for it as well as whoever holds it.
        let stand = |r: usize, way: &[&str]| -> Vec<String> {
            let did = there
                .iter()
                .filter(|n| steps[**n].role == r)
                .filter_map(|n| done.get(n));
            did.map(|w| w.to_string())
                .chain([way[r].to_string()])
                .collect()
        };
        let by = |n: usize, way: &[&str]| {
            done.get(&n)
                .copied()
                .unwrap_or(way[steps[n].role])
                .to_string()
        };
        let good: Vec<&Vec<&str>> = ways
            .iter()
            .filter(|w| {
                !own && kept.iter().all(|(a, b)| by(*a, w) != by(*b, w))
                    && apart.iter().all(|(a, b)| {
                        let other = stand(*b, w);
                        stand(*a, w).iter().all(|x| !other.contains(x))
                    })
            })
            .collect();
        let unnamed = (0..4).any(|r| {
            holders[r].is_empty()
                && (there
                    .iter()
                    .any(|n| steps[*n].role == r && !done.contains_key(n))
                    || apart.iter().any(|(a, b)| *a == r || *b == r))
        });
        // A person is missing for a role also where all the others could be filled.
        let expected = match (good.is_empty(), unnamed) {
            (true, _) => "broken",
            (_, true) => "open",
            _ => "holds",
        };
        if !exact {
            // Leaving it open is allowed. A firm answer has to be right, and everything else it says with it.
            if said["verdict"] == "open" {
                assert_eq!(said["faults"], json!([]), "{}", show());
                assert!(
                    said["checks"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .all(|c| c["verdict"] != "broken"),
                    "{}",
                    show()
                );
                *seen.entry("left open").or_insert(0) += 1;
                continue;
            }
            *seen.entry("firm").or_insert(0) += 1;
        }
        assert_eq!(said["verdict"], expected, "{}", show());
        *seen.entry(expected).or_insert(0) += 1;
        if done.is_empty() && skipped.is_empty() {
            assert_eq!(
                said,
                answer(&model, &asked(false)).unwrap(),
                "An empty case says nothing"
            );
        }
        // Only what reviews or settles is a check.
        let checks: BTreeSet<&str> = said["checks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["step"].as_str().unwrap())
            .collect();
        let should: BTreeSet<&str> = there
            .iter()
            .filter(|n| steps[**n].kind == "settlement" || steps[**n].reviews.is_some())
            .map(|n| steps[*n].id.as_str())
            .collect();
        if exact {
            assert_eq!(checks, should, "{}", show());
        }
        if expected != "holds" {
            assert_eq!(said["staffing"], Value::Null);
            continue;
        }
        for c in said["checks"].as_array().unwrap() {
            let n = steps.iter().position(|s| c["step"] == *s.id).unwrap();
            let may: BTreeSet<String> = good.iter().map(|w| by(n, w)).collect();
            let told: BTreeSet<String> = c["may"]
                .as_array()
                .unwrap()
                .iter()
                .map(|w| w.as_str().unwrap().into())
                .collect();
            // With a step that may not happen only those are named who can in any case.
            let right = if exact {
                told == may
            } else {
                !told.is_empty() && told.is_subset(&may)
            };
            assert!(right, "{} {told:?} {may:?} {}", steps[n].id, show());
        }
        // The staffing it gives is one of those that work.
        let given = &said["staffing"];
        let fits =
            |w: &Vec<&str>| (0..4).all(|r| holders[r].is_empty() || given[ROLES[r]] == *w[r]);
        assert!(good.iter().any(|w| fits(w)), "{}", show());
    }
    for what in ["broken", "open", "holds", "refused", "firm", "left open"] {
        assert!(seen[what] > 500, "{seen:?}");
    }
}

/// However large the question, it is answered or left open soon.
#[test]
fn a_large_question_takes_no_long_time() {
    let start = std::time::Instant::now();
    let steps: Vec<_> = (0..500)
        .map(|n| match n % 2 {
            0 => (format!("s{n}"), "A", "work", None),
            _ => (format!("s{n}"), "B", "settlement", None),
        })
        .collect();
    let many = |from: usize| -> Vec<Value> {
        (from..from + 2_000)
            .map(|n| json!({"participant": format!("p{n}"), "substrate": "person"}))
            .collect()
    };
    // Many holders, of whom some hold both roles.
    let wide = json!({"holders": {"A": many(0), "B": many(1_000)}});
    assert_eq!(
        answer(&institution(&steps, &[]), &wide).unwrap()["verdict"],
        "holds"
    );
    // Everything is done, and one rule is there many times.
    let done: Vec<Value> = steps
        .iter()
        .map(|(id, r, ..)| json!({"step": id, "participant": format!("by {r}")}))
        .collect();
    let rules = vec![("A", "B"); 5_000];
    let said = answer(
        &institution(&steps, &rules),
        &json!({"holders": wide["holders"], "case": {"done": done}}),
    );
    assert_eq!(said.unwrap()["verdict"], "holds");
    // More steps than are looked at, each checking the one before, and the first one skipped.
    let chain: Vec<_> = (0..20_000)
        .map(|n: usize| {
            (
                format!("s{n}"),
                ROLES[n % 2],
                if n == 0 { "work" } else { "review" },
                n.checked_sub(1).map(|m| format!("s{m}")),
            )
        })
        .collect();
    let said = answer(
        &institution(&chain, &[]),
        &json!({"holders": wide["holders"], "case": {"skipped": ["s0"]}}),
    );
    assert_eq!(said.unwrap()["verdict"], "open");
    // Everybody signs in with one account.
    let same = |from: usize| -> Vec<Value> {
        (from..from + 40_000)
            .map(|n| json!({"participant": format!("p{n}"), "account": "u", "substrate": "person"}))
            .collect()
    };
    let said = answer(
        &office(),
        &json!({"holders": {"A": same(0), "B": same(40_000), "C": same(80_000)}}),
    );
    assert_eq!(said.unwrap()["verdict"], "broken");
    // A ring of roles that are all hard to fill, and another one where each can wait for the next.
    for (holders, verdicts) in [(2, ["open", "holds"]), (3, ["holds", "holds"])] {
        let role = |n: usize| format!("r{}", n % 20_000);
        let all: Vec<Value> = (0..holders)
            .map(|n| json!({"participant": format!("p{n}"), "substrate": "person"}))
            .collect();
        let ring = json!({
            "world_ref": null, "interactions": [], "roles": (0..20_000).map(|n| json!({"name": role(n)})).collect::<Vec<_>>(),
            "policies": (0..20_000).map(|n| json!({"separates": [role(n), role(n + 1)]})).collect::<Vec<_>>(),
        });
        let named: BTreeMap<String, &Vec<Value>> = (0..20_000).map(|n| (role(n), &all)).collect();
        let said = answer(&ring, &json!({"holders": named})).unwrap();
        assert!(
            verdicts.contains(&said["verdict"].as_str().unwrap()),
            "{holders}"
        );
    }
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}

#[test]
fn a_model_and_its_projected_document_get_the_same_answer() {
    let mut dice = Dice(11);
    let (mut verdicts, mut models) = (BTreeSet::new(), 0);
    for _ in 0..400 {
        let mut s = String::from("@namespace \"org\"\n@version \"1.0.0\"\n@owner \"t\"\nentity \"Unit\"\nentity \"Actor\"\n");
        for r in ROLES {
            s += &format!("role \"{r}\"\nrole_binding \"{r}\" for \"Unit\"\n");
        }
        for n in 0..2 + dice.roll(3) {
            let kind = ["work", "review", "settlement", "intake", "decision"][dice.roll(5)];
            let mut more = match dice.roll(6) {
                0 => "@when \"risk = high\"\n",
                1 => "@when \"risk = low\"\n",
                2 => "@requires_person true\n",
                _ => "",
            }
            .to_string();
            if kind == "review" && n > 0 {
                more += &format!("@reviews \"s{}\"\n", dice.roll(n));
            }
            s += &format!("resource \"R{n}\"\nflow \"R{n}\"\n @interaction \"s{n}\"\n @performed_by \"{}\"\n @kind \"{kind}\"\n {more} @basis \"declared\"\n @source [\"T#1\"]\n from \"Unit\" to \"Unit\"\n quantity 1\n", ROLES[dice.roll(4)]);
        }
        if dice.roll(3) == 0 {
            s += "policy apart per constraint obligation priority 1\n @tags [\"separates:A|B\"]\n as: 1 = 1\n";
        }
        for n in 0..dice.roll(7) {
            let who = ["Ann", "ann ", "Bo", "Cy", " "][dice.roll(5)];
            let kind = ["person", "person", "person", "expert", "odd"][dice.roll(5)];
            s += &format!("instance a{n} of \"Actor\" {{ role: \"{}\", participant: \"{who}\", substrate: \"{kind}\" }}\n", ROLES[dice.roll(4)]);
        }
        let Ok(graph) = domainforge_core::parse_to_graph(&s) else {
            continue;
        };
        models += 1;
        let file =
            &project_institution_in_memory(&graph, "world:org@sha256:0").unwrap()[INSTITUTION_FILE];
        let said = answer(&serde_json::from_str(file).unwrap(), &json!({})).unwrap();
        let listed = assignment_checks(&graph).unwrap();
        for c in said["checks"].as_array().unwrap() {
            assert!(listed.iter().any(|x| c["step"] == *x.step), "{s}\n{said}");
        }
        for c in listed {
            let Some(told) = said["checks"]
                .as_array()
                .unwrap()
                .iter()
                .find(|x| x["step"] == *c.step)
            else {
                assert_eq!(c.verdict.key(), "open", "{s}"); // Listed only because it could not be read.
                continue;
            };
            // A model that is blocked anywhere says `holds` of nothing; the document has the gap, and so has the whole answer.
            if told["verdict"] != c.verdict.key() {
                assert_eq!(
                    (told["verdict"].as_str(), c.verdict.key()),
                    (Some("holds"), "open"),
                    "{s}\n{said}"
                );
                assert_eq!(said["verdict"], "broken", "{s}\n{said}");
            }
            verdicts.insert(c.verdict.key());
        }
    }
    assert!(models > 300 && verdicts.len() == 3, "{models} {verdicts:?}");
}

#[test]
fn whoever_did_the_work_cannot_settle_it_after_the_roles_have_changed_hands() {
    let asked = json!({"holders": one_each("Di", "Bo", "Ann"), "case": {"done": [{"step": "make", "participant": "ann"}]}});
    let said = answer(&office(), &asked).unwrap();
    assert_eq!(said["verdict"], "broken");
    assert_eq!(said["faults"][0]["element"], "C, whoever did make");
    // As things stand for the next case nothing is wrong.
    let next = answer(&office(), &json!({"holders": one_each("Di", "Bo", "Ann")})).unwrap();
    assert_eq!(next["verdict"], "holds");
    assert_eq!(check(&next, "close")["may"], json!(["Ann"]));
}

#[test]
fn a_step_that_may_not_happen_breaks_nothing() {
    for (fast, slow, verdict) in [
        ("urgent = true", "urgent = false", "open"),
        ("risk = high", "risk != high", "open"),
        ("tier = 1", "tier = 2", "open"),
        ("amount < 5", "amount > 10", "open"),
        ("risk = high", "risk = low", "holds"),
        ("risk = high", "risk = high", "broken"),
    ] {
        for person in [false, true] {
            let mut model = institution(
                &[
                    ("fast".into(), "A", "work", None),
                    ("slow".into(), "B", "work", None),
                    ("close".into(), "C", "settlement", None),
                ],
                &[],
            );
            model["interactions"][0]["when"] = json!(fast);
            model["interactions"][1]["when"] = json!(slow);
            model["interactions"][1]["requires_person"] = json!(person);
            let who = |p: &str, s: &str| json!([{"participant": p, "substrate": s}]);
            let holders = json!({"A": who("Ann", "person"), "B": who("Bo", if person { "program" } else { "person" }), "C": who("Bo", "person")});
            let said = answer(&model, &json!({"holders": holders, "case": {"done": [{"step": "fast", "participant": "Ann"}]}})).unwrap();
            assert_eq!(said["verdict"], verdict, "{fast}, {slow}, {person}: {said}");
            assert_eq!(said["faults"] == json!([]), verdict != "broken", "{said}");
        }
    }
}

#[test]
fn what_was_done_settles_the_facts_all_together() {
    for (done, pending, verdict) in [
        (["x >= 5", "x <= 5"], ["x != 5", ""], "open"), // Each leaves room for it, and both together none.
        (["x >= 5", "x >= 5"], ["x < 9", "x > 9"], "open"),
        (["x >= 5", "x >= 5"], ["x < 9", "x > 6"], "broken"),
        (["x != 5", "x != 5"], ["x >= 5", "x <= 5"], "open"), // Only all three rule each other out.
        (["x >= 5", "x <= 5"], ["x = 5", ""], "broken"),
    ] {
        let mut model = institution(
            &["a", "b", "make", "close"].map(|id| {
                let kind = if id == "close" { "settlement" } else { "work" };
                (
                    id.to_string(),
                    if id == "close" { "B" } else { "A" },
                    kind,
                    None,
                )
            }),
            &[],
        );
        for (n, when) in done.iter().chain(&pending).enumerate() {
            model["interactions"][n]["when"] = if when.is_empty() {
                json!(null)
            } else {
                json!(when)
            };
        }
        let who = json!([{"participant": "Ann", "substrate": "person"}]);
        let by = |step: &str| json!({"step": step, "participant": "Cy"});
        let asked = json!({"holders": {"A": who, "B": who}, "case": {"done": [by("a"), by("b")]}});
        let said = answer(&model, &asked).unwrap();
        assert_eq!(said["verdict"], verdict, "{done:?} {pending:?} {said}");
    }
}

#[test]
fn a_check_is_kept_apart_however_its_condition_is_written() {
    for (work, check, verdict) in [
        ("risk = high", "risk = high", "broken"),
        ("risk = high", "risk=high", "broken"),
        ("risk = high", "risk = \"HIGH\"", "broken"),
        ("risk = high", "risk != low", "broken"),
        ("level > 1", "level > 5", "broken"),
        ("level = 5", "level = 5.0", "broken"),
        ("level >= 5", "level <= 5", "broken"),
        ("level < 5", "level > 10", "open"),
        ("level = 5", "level != 5.0", "open"),
        ("urgent = true", "urgent = false", "open"),
        ("risk = high", "risk = low", "holds"),
    ] {
        let mut model = office();
        model["interactions"][0]["when"] = json!(work);
        model["interactions"][1]["when"] = json!(check);
        let said = answer(&model, &json!({"holders": one_each("Ann", "Ann", "Cy")})).unwrap();
        assert_eq!(said["verdict"], verdict, "{work}, {check}: {said}");
    }
}

#[test]
fn one_account_under_two_names_is_one_person() {
    let holder = |name: &str, account: &str| json!([{"participant": name, "account": account, "substrate": "person"}]);
    let asked = |c: &str| json!({"holders": {"A": holder("Ann", "u1"), "B": holder("Bo", "u2"), "C": holder("A. Smith", c)}});
    assert_eq!(
        answer(&office(), &asked("u1")).unwrap()["verdict"],
        "broken"
    );
    assert_eq!(answer(&office(), &asked("u3")).unwrap()["verdict"], "holds");
    // Only the last line shows that the first two are one.
    let late = json!({"holders": {"A": holder("Ann", "u1"), "B": holder("Bo", "u2"), "C": [
        {"participant": "Cy", "account": "u3", "substrate": "person"}]},
        "case": {"done": [{"step": "look", "participant": "Cy", "account": "u1"}]}});
    assert_eq!(answer(&office(), &late).unwrap()["verdict"], "broken");
}

#[test]
fn what_will_not_happen_keeps_nobody_apart() {
    let asked = |skipped: Value| json!({"holders": one_each("Ann", "Ann", "Bo"), "case": {"skipped": skipped}});
    assert_eq!(
        answer(&office(), &asked(json!([]))).unwrap()["verdict"],
        "broken"
    );
    let said = answer(&office(), &asked(json!(["make"]))).unwrap();
    assert_eq!(said["verdict"], "holds");
    assert_eq!(said["checks"].as_array().unwrap().len(), 1); // Its check does not happen either.
}

#[test]
fn a_question_that_cannot_be_read_is_refused_and_never_answered() {
    let refused = |asked: Value| answer(&office(), &asked).unwrap_err();
    let someone = json!({"participant": "Ann", "substrate": "person"});
    for (asked, why) in [
        (json!({"holder": {}}), "no field `holder`"),
        (json!({"holders": {"Z": []}}), "no role Z"),
        (json!({"holders": {"A": someone}}), "a list for A"),
        (
            json!({"holders": {"A": [{"participant": "Ann"}]}}),
            "needs `substrate`",
        ),
        (
            json!({"holders": {"A": [{"participant": " ", "substrate": "person"}]}}),
            "needs `participant`",
        ),
        (
            json!({"holders": {"A": [{"participant": "Ann", "substrate": "robot"}]}}),
            "cannot be a robot",
        ),
        (
            json!({"case": {"done": [{"step": "no", "participant": "Ann"}]}}),
            "no step no",
        ),
        (
            json!({"case": {"done": [{"step": "make"}]}}),
            "needs `participant`",
        ),
        (
            json!({"case": {"done": [{"step": "make", "participant": "Ann"}], "skipped": ["make"]}}),
            "done and as skipped",
        ),
        (
            json!({"case": {"done": [{"step": "look", "participant": "Ann"}], "skipped": ["make"]}}),
            "was skipped",
        ),
    ] {
        assert!(
            refused(asked.clone()).contains(why),
            "{asked}: {}",
            refused(asked.clone())
        );
    }
    assert!(answer(&json!({}), &json!({})).is_err());
    // Nobody else may have looked at the document. What the projection would block is refused, unless it says so itself.
    let change = |path: &str, to: Value| {
        let mut model = office();
        model["policies"] = json!([{"separates": ["A", "B"]}]);
        *model.pointer_mut(path).unwrap() = to;
        model
    };
    for (path, to, why) in [
        ("/interactions/0/kind", json!("Work"), "no step can be"),
        ("/interactions/0/performed_by", json!("Z"), "role Z"),
        (
            "/interactions/0/when",
            json!("risk = low and urgent"),
            "cannot be read",
        ),
        ("/interactions/0/reviews", json!("look"), "reviews itself"),
        ("/interactions/1/reviews", json!("mkae"), "does not exist"),
        ("/interactions/1/reviews", json!("look"), "reviews itself"),
        (
            "/interactions/1/reviews",
            json!(null),
            "does not say of what",
        ),
        ("/interactions/1/id", json!("make"), "Two steps"),
        ("/roles/0/name", json!("B"), "Two roles"),
        ("/policies/0/separates", json!(["A", "Z"]), "role Z"),
        (
            "/policies/0/separates",
            json!(["A", "A"]),
            "apart from itself",
        ),
        ("/policies/0/separates", json!(["A"]), "two roles"),
    ] {
        let mut model = change(path, to);
        let said = answer(&model, &json!({"holders": one_each("Ann", "Ann", "Ann")})).unwrap_err();
        assert!(said.contains(why), "{path}: {said}");
        model["gaps"] = json!([{"code": "ANY", "blocks": true}]);
        if let Ok(said) = answer(&model, &json!({})) {
            assert_eq!(said["verdict"], "open", "{path}");
        }
    }
}

#[test]
fn nobody_named_is_open_and_another_team_is_not_known_to_be_a_person() {
    let mut office = office();
    let holders = json!({"A": [{"participant": "Ann", "substrate": "person"}], "B": [{"participant": "Bo", "substrate": "person"}]});
    assert_eq!(
        answer(&office, &json!({"holders": holders})).unwrap()["verdict"],
        "open"
    );
    office["interactions"][2]["requires_person"] = json!(true);
    let mut with = holders.clone();
    for (substrate, verdict) in [
        ("institution", "open"),
        ("program", "broken"),
        ("person", "holds"),
    ] {
        with["C"] = json!([{"participant": "Cy", "substrate": substrate}]);
        assert_eq!(
            answer(&office, &json!({"holders": with})).unwrap()["verdict"],
            verdict,
            "{substrate}"
        );
    }
}

#[cfg(feature = "cli")]
#[test]
fn the_command_answers_for_a_model_and_for_a_document() {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("institution.json");
    std::fs::write(&file, office().to_string()).unwrap();
    let run = |asked: Value, more: &[&str]| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_domainforge"))
            .arg("feasibility")
            .arg(&file)
            .args(["--asked", "-"])
            .args(more)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        c.stdin
            .take()
            .unwrap()
            .write_all(asked.to_string().as_bytes())
            .unwrap();
        let out = c.wait_with_output().unwrap();
        (
            out.status.code(),
            serde_json::from_slice::<Value>(&out.stdout).unwrap_or_default(),
        )
    };
    let broken = json!({"holders": one_each("Ann", "Bo", "Ann")});
    let (code, said) = run(broken.clone(), &[]);
    assert_eq!((code, said["verdict"].as_str()), (Some(0), Some("broken")));
    assert_eq!(run(broken, &["--require"]).0, Some(3));
    assert_eq!(
        run(
            json!({"holders": one_each("Ann", "Bo", "Cy")}),
            &["--require"]
        )
        .0,
        Some(0)
    );
    assert_eq!(run(json!({"holders": 1}), &[]).0, Some(2));

    let model = dir.path().join("m.sea");
    std::fs::write(&model, "@namespace \"org\"\n@version \"1.0.0\"\n@owner \"t\"\nentity \"Unit\"\nentity \"Actor\"\nrole \"A\"\nrole_binding \"A\" for \"Unit\"\nresource \"R\"\nflow \"R\"\n @interaction \"close\"\n @performed_by \"A\"\n @kind \"settlement\"\n @basis \"declared\"\n @source [\"T#1\"]\n from \"Unit\" to \"Unit\"\n quantity 1\ninstance a of \"Actor\" { role: \"A\", participant: \"Ann\", substrate: \"person\" }\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_domainforge"))
        .arg("feasibility")
        .arg(&model)
        .output()
        .unwrap();
    let said: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(said["staffing"], json!({"A": "Ann"}));
    assert!(said["world_ref"]
        .as_str()
        .unwrap()
        .starts_with("world:org@sha256:"));
}
