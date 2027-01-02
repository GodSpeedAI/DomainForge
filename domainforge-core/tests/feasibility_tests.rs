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

#[test]
fn the_answer_for_a_case_is_the_same_as_trying_every_way() {
    let mut dice = Dice(7);
    let mut seen = BTreeMap::new();
    for _ in 0..3_000 {
        let count = 2 + dice.roll(4);
        let mut steps: Vec<(String, &str, &str, Option<String>)> = Vec::new();
        for n in 0..count {
            let kind = ["work", "review", "settlement"][dice.roll(3)];
            let reviews = (kind == "review" && n > 0).then(|| format!("s{}", dice.roll(n)));
            let kind = if kind == "review" && n == 0 {
                "work"
            } else {
                kind
            };
            steps.push((format!("s{n}"), ROLES[dice.roll(4)], kind, reviews));
        }
        let mut apart = Vec::new();
        if dice.roll(3) == 0 {
            let a = dice.roll(4);
            apart.push((ROLES[a], ROLES[(a + 1 + dice.roll(3)) % 4]));
        }
        let holders: BTreeMap<&str, Vec<&str>> = ROLES
            .iter()
            .map(|r| {
                let mut all: Vec<&str> = (0..1 + dice.roll(3))
                    .map(|_| PEOPLE[dice.roll(4)])
                    .collect();
                all.sort_unstable();
                all.dedup();
                (*r, all)
            })
            .collect();
        // Any step may be done already, by anybody: whoever held the role then may be somebody else now.
        let done: BTreeMap<&str, &str> = steps
            .iter()
            .filter(|_| dice.roll(3) == 0)
            .map(|(id, ..)| {
                (
                    id.as_str(),
                    PEOPLE[(id.len() + id.as_bytes()[1] as usize * 7) % 4],
                )
            })
            .collect();

        // Every way to fill the roles, each step then done by whoever did it or holds its role.
        let ways: Vec<Vec<&str>> = ROLES.iter().fold(vec![vec![]], |all, r| {
            all.iter()
                .flat_map(|w: &Vec<&str>| {
                    holders[r]
                        .iter()
                        .map(move |p| [w.clone(), vec![*p]].concat())
                })
                .collect()
        });
        let role = |r: &str| ROLES.iter().position(|x| *x == r).unwrap();
        // The model itself is at fault where one role does and settles; there no naming helps.
        let own = steps.iter().any(|(c, r, kind, reviews)| {
            steps.iter().any(|(w, q, k, _)| {
                c != w
                    && r == q
                    && !done.contains_key(c.as_str())
                    && !done.contains_key(w.as_str())
                    && (reviews.as_ref() == Some(w) || (*kind == "settlement" && *k == "work"))
            })
        });
        let good: Vec<&Vec<&str>> = ways
            .iter()
            .filter(|way| {
                let by = |id: &str, r: &str| done.get(id).copied().unwrap_or(way[role(r)]);
                !own && steps.iter().all(|(c, r, kind, reviews)| {
                    steps.iter().all(|(w, q, k, _)| {
                        let kept = reviews.as_ref() == Some(w)
                            || (*kind == "settlement" && *k == "work" && c != w);
                        let ruled = apart
                            .iter()
                            .any(|(a, b)| (a == r && b == q) || (a == q && b == r));
                        !(kept || ruled) || by(c, r) != by(w, q)
                    })
                })
            })
            .collect();

        let done_list: Vec<Value> = done
            .iter()
            .map(|(s, w)| json!({"step": s, "participant": w}))
            .collect();
        let asked = json!({"holders": held(&holders), "case": {"done": done_list}});
        let model = institution(&steps, &apart);
        let said = answer(&model, &asked).unwrap();
        // A rule about roles that have no step here binds nobody in this case.
        let expected = if good.is_empty() { "broken" } else { "holds" };
        assert_eq!(said["verdict"], expected, "{model}\n{asked}\n{said}");
        *seen.entry(expected).or_insert(0) += 1;
        if good.is_empty() {
            continue;
        }
        for c in said["checks"].as_array().unwrap() {
            let id = c["step"].as_str().unwrap();
            let r = steps.iter().find(|s| s.0 == id).unwrap().1;
            let may: BTreeSet<&str> = good
                .iter()
                .map(|w| done.get(id).copied().unwrap_or(w[role(r)]))
                .collect();
            let told: BTreeSet<&str> = c["may"]
                .as_array()
                .unwrap()
                .iter()
                .map(|w| w.as_str().unwrap())
                .collect();
            assert_eq!(told, may, "{id}\n{model}\n{asked}\n{said}");
        }
        // The staffing it gives is one of those that work.
        let staffing = &said["staffing"];
        assert!(
            good.iter()
                .any(|w| ROLES.iter().zip(w.iter()).all(|(r, p)| staffing[*r] == *p)),
            "{model}\n{asked}\n{said}"
        );
    }
    assert!(seen["broken"] > 300 && seen["holds"] > 300, "{seen:?}");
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
            let kind = ["work", "review", "settlement"][dice.roll(3)];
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
        for c in assignment_checks(&graph).unwrap() {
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
