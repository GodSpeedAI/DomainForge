//! Whether work can be given out at all: nobody checks or settles what they worked on.

#![cfg(feature = "cli")]

use domainforge_core::graph::Graph;
use domainforge_core::parse_to_graph;
use domainforge_core::projection::institution::{
    assignment_checks, project_institution_in_memory, Verdict, INSTITUTION_FILE,
};
use serde_json::Value;

type Row<'a> = (&'a str, &'a str, &'a str, &'a str);

/// Steps as (id, role, kind, more annotations), rules as pairs kept apart, actors as (role, participant, substrate).
fn graph(steps: &[Row], apart: &[(&str, &str)], actors: &[(&str, &str, &str)]) -> Graph {
    let mut s = String::from(
        "@namespace \"org\"\n@version \"1.0.0\"\n@owner \"t\"\nentity \"Unit\"\nentity \"Actor\"\n",
    );
    let mut roles = vec!["A", "B", "C", "D"];
    for (role, ..) in actors {
        // "", "b" and "Nobody" stand for a role that is not declared.
        if !["", "b", "Nobody"].contains(role) {
            roles.push(role);
        }
    }
    roles.sort_unstable();
    roles.dedup();
    for role in roles {
        s += &format!("role \"{role}\"\nrole_binding \"{role}\" for \"Unit\"\n");
    }
    for (n, (id, role, kind, more)) in steps.iter().enumerate() {
        s += &format!("resource \"R{n}\"\nflow \"R{n}\"\n @interaction \"{id}\"\n @performed_by \"{role}\"\n @kind \"{kind}\"\n {more}\n @basis \"declared\"\n @source [\"T#1\"]\n from \"Unit\" to \"Unit\"\n quantity 1\n");
    }
    for (n, (a, b)) in apart.iter().enumerate() {
        s += &format!("policy apart_{n} per constraint obligation priority 1\n @tags [\"separates:{a}|{b}\"]\n as: 1 = 1\n");
    }
    for (n, (role, who, substrate)) in actors.iter().enumerate() {
        s += &format!("instance actor_{n} of \"Actor\" {{ role: \"{role}\", participant: \"{who}\", substrate: \"{substrate}\" }}\n");
    }
    parse_to_graph(&s).unwrap_or_else(|e| panic!("{e:?}\n{s}"))
}

fn verdict(g: &Graph, step: &str) -> Verdict {
    let all = assignment_checks(g).unwrap();
    all.iter().find(|c| c.step == step).expect(step).verdict
}

fn blocks(g: &Graph) -> Vec<String> {
    let world = "world:org@sha256:0000000000000000000000000000000000000000000000000000000000000000";
    let file = &project_institution_in_memory(g, world).unwrap()[INSTITUTION_FILE];
    let all: Value = serde_json::from_str(file).unwrap();
    let gaps = all["gaps"].as_array().unwrap().iter();
    gaps.filter(|g| g["blocks"] == true)
        .map(|g| g["code"].as_str().unwrap().to_string())
        .collect()
}

const WORK: Row = ("make", "A", "work", "");
const SETTLE: Row = ("close", "B", "settlement", "");

#[test]
fn a_role_that_works_and_settles_can_never_be_filled() {
    let g = graph(&[WORK, ("close", "A", "settlement", "")], &[], &[]);
    assert_eq!(verdict(&g, "close"), Verdict::Broken);
    assert_eq!(blocks(&g), ["SETTLES_OWN_WORK"]);
    // The step between hides nothing: every work step counts, not only the last.
    let g = graph(
        &[
            WORK,
            ("polish", "C", "work", "@after [\"make\"]"),
            ("close", "A", "settlement", "@after [\"polish\"]"),
        ],
        &[],
        &[],
    );
    assert_eq!(blocks(&g), ["SETTLES_OWN_WORK"]);
}

#[test]
fn nobody_named_yet_leaves_it_open_and_stops_nothing() {
    let g = graph(&[WORK, SETTLE], &[], &[("A", "Ann", "person")]);
    assert_eq!(verdict(&g, "close"), Verdict::Open);
    assert!(blocks(&g).is_empty());
}

#[test]
fn one_person_under_two_spellings_is_one_person() {
    let two = |b: &str| {
        graph(
            &[WORK, SETTLE],
            &[],
            &[("A", "Ann Lee", "person"), ("B", b, "person")],
        )
    };
    assert_eq!(verdict(&two("Bo"), "close"), Verdict::Holds);
    assert!(blocks(&two("Bo")).is_empty());
    let g = two("ann  LEE");
    assert_eq!(verdict(&g, "close"), Verdict::Broken);
    assert_eq!(blocks(&g), ["NOT_ENOUGH_DIFFERENT_PEOPLE"]);
}

#[test]
fn each_pair_can_be_met_and_all_together_cannot() {
    // Three roles that all stay apart, and two people who may hold any of them.
    let steps = [
        WORK,
        ("check", "B", "review", "@reviews \"make\""),
        ("close", "C", "settlement", ""),
    ];
    let any = |people: &[&'static str]| -> Vec<(&'static str, &'static str, &'static str)> {
        ["A", "B", "C"]
            .iter()
            .flat_map(|r| people.iter().map(move |p| (*r, *p, "person")))
            .collect()
    };
    let g = graph(&steps, &[("B", "C")], &any(&["Ann", "Bo"]));
    assert_eq!(blocks(&g), ["NOT_ENOUGH_DIFFERENT_PEOPLE"]);
    assert_eq!(verdict(&g, "close"), Verdict::Broken);
    let g = graph(&steps, &[("B", "C")], &any(&["Ann", "Bo", "Cy"]));
    assert!(blocks(&g).is_empty());
    assert_eq!(verdict(&g, "close"), Verdict::Holds);
}

#[test]
fn a_step_for_a_person_is_not_met_by_a_program() {
    let steps = [WORK, ("close", "B", "settlement", "@requires \"person\"")];
    let g = graph(
        &steps,
        &[],
        &[("A", "Ann", "person"), ("B", "Bot", "expert")],
    );
    assert_eq!(verdict(&g, "close"), Verdict::Broken);
    assert_eq!(blocks(&g), ["NO_PERSON_FOR_ROLE"]);
}

#[test]
fn conditions_count_only_where_they_are_sure() {
    let with = |one: &str, two: &str| {
        graph(
            &[
                ("make", "A", "work", one),
                ("close", "A", "settlement", two),
            ],
            &[],
            &[],
        )
    };
    let (low, high) = ("@when \"risk = low\"", "@when \"risk = high\"");
    // One person may do both, since they never meet in one case. Who that is has to be named before it holds.
    assert_eq!(verdict(&with(low, high), "close"), Verdict::Open);
    assert!(blocks(&with(low, high)).is_empty());
    let steps = [
        ("make", "A", "work", low),
        ("close", "A", "settlement", high),
    ];
    let named = graph(&steps, &[], &[("A", "Ann", "person")]);
    assert_eq!(verdict(&named, "close"), Verdict::Holds);
    for (a, b) in [
        (low, ""),
        (low, low),
        (low, "@when \"size > 3\""),
        ("@when \"n = 1\"", "@when \"n = 1.0\""),
        ("@when \"n < 10\"", "@when \"n > 5\""),
    ] {
        assert_eq!(verdict(&with(a, b), "close"), Verdict::Broken, "{a} {b}");
    }
    for (a, b) in [
        ("@when \"n = 1\"", "@when \"n != 1.0\""),
        ("@when \"n > 3\"", "@when \"n < 2\""),
    ] {
        assert_eq!(verdict(&with(a, b), "close"), Verdict::Open, "{a} {b}");
        assert!(blocks(&with(a, b)).is_empty());
    }
}

/// The search against plain trying of every way to fill four roles with two or three people.
#[test]
fn the_answer_is_the_same_as_trying_every_way() {
    let people = ["Ann", "Bo", "Cy"];
    let (roles, mut seen) = (["A", "B", "C", "D"], [0usize; 2]);
    for n in 0..240usize {
        let apart: Vec<(&str, &str)> = [(0, 2), (0, 3), (1, 2), (1, 3), (2, 3)]
            .iter()
            .enumerate()
            .filter(|(bit, _)| (n * 7) >> bit & 1 == 1)
            .map(|(_, (a, b))| (roles[*a], roles[*b]))
            .collect();
        let may: Vec<Vec<&str>> = (0..4)
            .map(|r| {
                let some: Vec<&str> = people
                    .iter()
                    .enumerate()
                    .filter(|(p, _)| (n * 31 + 11) >> (r * 2 + p) & 1 == 1)
                    .map(|(_, p)| *p)
                    .collect();
                if some.is_empty() {
                    vec![people[(n + r) % 2]]
                } else {
                    some
                }
            })
            .collect();
        let actors: Vec<_> = (0..4)
            .flat_map(|r| {
                may[r]
                    .iter()
                    .map(move |p| (["A", "B", "C", "D"][r], *p, "person"))
            })
            .collect();
        let g = graph(&[WORK, SETTLE], &apart, &actors);
        let mut ways = false;
        for a in &may[0] {
            for b in &may[1] {
                for c in &may[2] {
                    for d in &may[3] {
                        let who = |r: &str| match r {
                            "A" => a,
                            "B" => b,
                            "C" => c,
                            _ => d,
                        };
                        ways |= a != b && apart.iter().all(|(x, y)| who(x) != who(y));
                    }
                }
            }
        }
        assert_eq!(blocks(&g).is_empty(), ways, "{apart:?} {may:?}");
        seen[ways as usize] += 1;
    }
    assert!(
        seen.iter().all(|n| *n > 20),
        "both answers have to occur: {seen:?}"
    );
}

/// Written so that the search has to give up: it may then say that it does not know, and never that it cannot be done.
#[test]
fn too_many_ways_to_try_is_open_and_never_a_refusal() {
    let mut s = String::from(
        "@namespace \"org\"\n@version \"1.0.0\"\n@owner \"t\"\nentity \"Unit\"\nentity \"Actor\"\n",
    );
    for r in 0..12 {
        s += &format!("role \"R{r}\"\nrole_binding \"R{r}\" for \"Unit\"\nresource \"S{r}\"\nflow \"S{r}\"\n @interaction \"s{r}\"\n @performed_by \"R{r}\"\n @kind \"{}\"\n @basis \"declared\"\n @source [\"T#1\"]\n from \"Unit\" to \"Unit\"\n quantity 1\n", if r == 0 { "settlement" } else { "work" });
        for p in 0..11 {
            s += &format!("instance a_{r}_{p} of \"Actor\" {{ role: \"R{r}\", participant: \"P{p}\", substrate: \"person\" }}\n");
        }
        for o in 0..r {
            s += &format!("policy apart_{o}_{r} per constraint obligation priority 1\n @tags [\"separates:R{o}|R{r}\"]\n as: 1 = 1\n");
        }
    }
    let g = parse_to_graph(&s).unwrap();
    assert_eq!(verdict(&g, "s0"), Verdict::Open);
    assert!(blocks(&g).is_empty());
}

/// What the model leaves unclear is never ground for an answer, and no answer contradicts the manifest.
#[test]
fn what_cannot_be_read_for_certain_is_open() {
    let same = |work: &str, close: &str| {
        graph(
            &[
                ("make", "A", "work", work),
                ("close", "A", "settlement", close),
            ],
            &[],
            &[],
        )
    };
    let open = [
        // One value in two spellings, by the meaning EGM.md gives a condition.
        ("@when \"grade = élevé\"", "@when \"grade = ÉLEVÉ\""),
        ("@when \"ok = true\"", "@when \"ok = yes\""),
        // Two conditions in one, a list where a text belongs, a kind that is no text.
        (
            "@when \"risk = low and urgent = yes\"",
            "@when \"risk = high\"",
        ),
        ("@when \"risk = low\"", "@when [\"risk = high\"]"),
        ("@requires \"robot\"", ""),
    ];
    for (a, b) in open {
        assert_eq!(verdict(&same(a, b), "close"), Verdict::Open, "{a} {b}");
    }
    // The same condition written with other spaces and capitals is the same condition.
    let g = same("@when \"grade = high\"", "@when \"grade = ' HIGH '\"");
    assert_ne!(verdict(&g, "close"), Verdict::Holds);
    let kind = graph(&[WORK, ("close", "A", "settle", "")], &[], &[]);
    assert_eq!(verdict(&kind, "close"), Verdict::Open);
}

/// A role that is only kept apart matters as much as one that does the work.
#[test]
fn a_separated_role_that_nobody_is_named_for_leaves_it_open() {
    let (ann, bo) = (("A", "Ann", "person"), ("B", "Bo", "person"));
    let says = |apart: &[(&str, &str)], actors: &[(&str, &str, &str)]| {
        verdict(&graph(&[WORK, SETTLE], apart, actors), "close")
    };
    assert_eq!(says(&[("B", "C")], &[ann, bo]), Verdict::Open);
    assert_eq!(says(&[("B", "C"), ("C", "D")], &[ann, bo]), Verdict::Open);
    let held = |who| says(&[("B", "C")], &[ann, bo, ("C", who, "person")]);
    assert_eq!((held("Bo"), held("Cy")), (Verdict::Broken, Verdict::Holds));
    // Also where it is tied to neither: those named later may not be able to stay apart, and then the model is blocked.
    assert_eq!(says(&[("C", "D")], &[ann, bo]), Verdict::Open);
}

/// Whether two steps meet in one case can be unknown although each condition is clear. What holds has to hold either way, and what
/// is broken has to be broken either way.
#[test]
fn no_firm_answer_changes_when_it_is_known_which_steps_meet() {
    const KIND: &[&str] = &["work", "settlement", "decision", "review"];
    let (mut n, mut seen) = (5u64, [0usize; 3]);
    let mut next = |most: usize| {
        n = n
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (n >> 33) as usize % most
    };
    for _ in 0..1_200 {
        let steps: Vec<(&str, &str, &str, usize)> = ["s0", "s1", "s2", "s3"]
            .into_iter()
            .map(|id| {
                let kind = if id == "s0" { "work" } else { KIND[next(4)] };
                (id, ["A", "B", "C", "D"][next(4)], kind, next(3))
            })
            .collect();
        let actors: Vec<_> = (0..3 + next(5))
            .map(|_| {
                let who = ["Ann", "Bo", "Cy"][next(3)];
                (["A", "B", "C", "D"][next(4)], who, "person")
            })
            .collect();
        let apart: &[(&str, &str)] = if next(2) == 0 { &[("C", "D")] } else { &[] };
        // No number meets the first two, and for an amount that is no number a person decides.
        let answers = |when: [&str; 3]| {
            let rows: Vec<Row> = steps
                .iter()
                .map(|(id, role, kind, w)| {
                    let more = match *kind {
                        "review" => "@reviews \"s0\"",
                        _ => when[*w],
                    };
                    (*id, *role, *kind, more)
                })
                .collect();
            assignment_checks(&graph(&rows, apart, &actors)).unwrap()
        };
        let unknown = answers(["@when \"amount < 5\"", "@when \"amount > 10\"", ""]);
        unknown.iter().for_each(|c| seen[c.verdict as usize] += 1);
        for known in [
            ["", "", ""],
            ["@when \"risk = low\"", "@when \"risk = high\"", ""],
        ] {
            let then = answers(known);
            for c in unknown.iter().filter(|c| c.verdict != Verdict::Open) {
                let now = then.iter().find(|t| t.step == c.step).unwrap();
                // Another step may break once it is known, and a blocked model says nothing firm of the rest.
                assert_eq!(
                    now.verdict, c.verdict,
                    "{steps:?} {actors:?} {known:?} {c:?} {now:?}"
                );
            }
        }
    }
    assert!(seen.iter().all(|n| *n > 20), "{seen:?}");
}

/// A role has one holder for all cases, so three cases that two people could each fill need three people together.
#[test]
fn one_choice_of_people_has_to_serve_every_case() {
    let (low, high, mid) = (
        "@when \"risk = low\"",
        "@when \"risk = high\"",
        "@when \"risk = mid\"",
    );
    let steps = [
        ("make_low", "A", "work", low),
        ("close_low", "B", "settlement", low),
        ("make_high", "B", "work", high),
        ("close_high", "C", "settlement", high),
        ("make_mid", "A", "work", mid),
        ("close_mid", "C", "settlement", mid),
    ];
    let named = |people: &[&'static str]| -> Vec<(&'static str, &'static str, &'static str)> {
        ["A", "B", "C"]
            .iter()
            .flat_map(|r| people.iter().map(move |p| (*r, *p, "person")))
            .collect()
    };
    let g = graph(&steps, &[], &named(&["Ann", "Bo"]));
    assert_eq!(blocks(&g), ["NOT_ENOUGH_DIFFERENT_PEOPLE"]);
    let g = graph(&steps, &[], &named(&["Ann", "Bo", "Cy"]));
    assert!(blocks(&g).is_empty());
}

#[test]
fn a_person_is_needed_and_has_to_be_named_as_one() {
    let close = ("close", "B", "settlement", "@requires \"person\"");
    let mut s = String::from("@namespace \"org\"\n@version \"1.0.0\"\n@owner \"t\"\nentity \"Unit\"\nentity \"Actor\"\nrole \"B\"\nrole_binding \"B\" for \"Unit\"\nresource \"R\"\nflow \"R\"\n @interaction \"close\"\n @performed_by \"B\"\n @kind \"settlement\"\n @requires \"person\"\n @basis \"declared\"\n @source [\"T#1\"]\n from \"Unit\" to \"Unit\"\n quantity 1\n");
    s += "instance b of \"Actor\" { role: \"B\", participant: \"Bot\" }\n";
    let g = parse_to_graph(&s).unwrap();
    assert_eq!(verdict(&g, "close"), Verdict::Open);
    // No work in the model at all, and still nobody who could do this step.
    let g = graph(&[close], &[], &[("B", "Bot", "expert")]);
    assert_eq!(verdict(&g, "close"), Verdict::Broken);
    assert_eq!(blocks(&g), ["NO_PERSON_FOR_ROLE"]);
}

/// Models put together from good, bad and unclear parts. Nothing holds in a model that is blocked, and a fault always blocks.
#[test]
fn the_contract_never_contradicts_the_manifest() {
    let extra = [
        "",
        "@when \"risk = low\"",
        "@when \"risk = HIGH\"",
        "@when \"a b\"",
        "@when [\"x = 1\"]",
        "@requires \"person\"",
        "@requires \"robot\"",
        "@reviews \"s0\"",
        "@reviews \"nowhere\"",
    ];
    let (kinds, roles) = (
        ["work", "settlement", "review", "decision", "nonsense"],
        ["A", "B", "C", "D", "E"],
    );
    let (mut n, mut seen) = (7u64, [0usize; 3]);
    let mut next = |most: usize| {
        n = n
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (n >> 33) as usize % most
    };
    for _ in 0..1_500 {
        let ids = ["s0", "s1", "s2"];
        let steps: Vec<Row> = ids
            .iter()
            .map(|id| {
                let usual = next(3) > 0;
                (
                    *id,
                    roles[next(if usual { 4 } else { 5 })],
                    kinds[next(if usual { 2 } else { 5 })],
                    extra[if usual { next(3) } else { next(9) }],
                )
            })
            .collect();
        let actors: Vec<_> = (0..next(7))
            .map(|_| {
                (
                    roles[next(4)],
                    ["Ann", "Bo", "ann", ""][next(4)],
                    ["person", "person", "expert", ""][next(4)],
                )
            })
            .collect();
        let apart: &[(&str, &str)] = if next(2) == 0 { &[("C", "D")] } else { &[] };
        let g = graph(&steps, apart, &actors);
        let (all, blocked) = (assignment_checks(&g).unwrap(), blocks(&g));
        for c in all {
            match c.verdict {
                Verdict::Holds => assert!(blocked.is_empty(), "{steps:?} {actors:?} {blocked:?}"),
                Verdict::Broken => assert!(!blocked.is_empty(), "{steps:?} {actors:?} {c:?}"),
                Verdict::Open => {}
            }
            seen[c.verdict as usize] += 1;
        }
    }
    assert!(
        seen.iter().all(|n| *n > 20),
        "every answer has to occur: {seen:?}"
    );
}

/// Seven roles that cannot be filled, and many rules beside them: what it costs does not grow with the rest of the model.
#[test]
fn a_large_model_is_answered_in_time() {
    let mut s = String::from("@namespace \"org\"\n@version \"1.0.0\"\n@owner \"t\"\nentity \"Unit\"\nentity \"Actor\"\nresource \"R\"\nflow \"R\"\n @interaction \"close\"\n @performed_by \"K0\"\n @kind \"settlement\"\n @basis \"declared\"\n @source [\"T#1\"]\n from \"Unit\" to \"Unit\"\n quantity 1\n");
    let mut rule = 0;
    let mut pair = |s: &mut String, a: String, b: String| {
        rule += 1;
        *s += &format!("policy apart_{rule} per constraint obligation priority 1\n @tags [\"separates:{a}|{b}\"]\n as: 1 = 1\n");
    };
    for r in 0..7 {
        s += &format!("role \"K{r}\"\nrole_binding \"K{r}\" for \"Unit\"\n");
        for p in 0..6 {
            s += &format!("instance k_{r}_{p} of \"Actor\" {{ role: \"K{r}\", participant: \"P{p}\", substrate: \"person\" }}\n");
        }
        (0..r).for_each(|o| pair(&mut s, format!("K{o}"), format!("K{r}")));
    }
    for m in 0..300 {
        for side in ["X", "Y"] {
            s += &format!("role \"{side}{m}\"\nrole_binding \"{side}{m}\" for \"Unit\"\ninstance {side}_{m} of \"Actor\" {{ role: \"{side}{m}\", participant: \"{side}{m}\", substrate: \"person\" }}\n");
        }
        pair(&mut s, format!("X{m}"), format!("Y{m}"));
    }
    let g = parse_to_graph(&s).unwrap();
    let start = std::time::Instant::now();
    let found = blocks(&g);
    assert_eq!(found, ["NOT_ENOUGH_DIFFERENT_PEOPLE"]);
    assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
}

/// A blank says as little as a missing entry, in every field and for every kind of step.
#[test]
fn a_blank_entry_says_nothing() {
    let open = |who: [&str; 2], kind: &str, needs: &str| {
        let steps = [WORK, ("close", "B", "settlement", needs)];
        let g = graph(&steps, &[], &[("A", who[0], "person"), ("B", who[1], kind)]);
        assert_eq!(verdict(&g, "close"), Verdict::Open, "{who:?} {kind:?}");
        assert!(blocks(&g).is_empty(), "{who:?} {kind:?}");
    };
    for blank in ["", "  "] {
        open(["Ann", blank], "person", "");
        open([blank, blank], "person", "");
        open(["Ann", "Bo"], blank, "@requires \"person\"");
    }
    // A word this reader does not know is no proof that it is not a person.
    open(["Ann", "Bo"], "Person", "@requires \"person\"");
}

/// One small conflict, one part too hard to search, and a pair that has nothing to do with either.
#[test]
fn what_could_not_be_searched_to_its_end_breaks_no_other_step() {
    let hard: Vec<String> = (0..12).map(|n| format!("H{n}")).collect();
    let people: Vec<String> = (0..11).map(|n| format!("p{n}")).collect();
    let mut steps: Vec<Row> = vec![
        ("a_make", "A0", "decision", ""),
        ("a_close", "A1", "review", "@reviews \"a_make\""),
        ("z_make", "Y", "decision", ""),
        ("z_close", "Z", "review", "@reviews \"z_make\""),
    ];
    steps.extend(
        hard.iter()
            .map(|h| (h.as_str(), h.as_str(), "decision", "")),
    );
    let mut apart = Vec::new();
    let mut actors = vec![
        ("A0", "one", "person"),
        ("A1", "one", "person"),
        ("Y", "yy", "person"),
        ("Z", "zz", "person"),
    ];
    for (n, h) in hard.iter().enumerate() {
        apart.extend(hard[..n].iter().map(|o| (o.as_str(), h.as_str())));
        actors.extend(people.iter().map(|p| (h.as_str(), p.as_str(), "person")));
    }
    let g = graph(&steps, &apart, &actors);
    assert_eq!(blocks(&g), ["NOT_ENOUGH_DIFFERENT_PEOPLE"]);
    assert_eq!(verdict(&g, "z_close"), Verdict::Open);
    assert_eq!(verdict(&g, "a_close"), Verdict::Broken);
}

/// The rule of the whole module: an answer that is not `open` is the answer however the unclear parts turn out. Models with one to
/// three unclear spots, anywhere an entry can be unclear, against every way of filling them in.
#[test]
fn no_firm_answer_changes_when_the_unclear_is_filled_in() {
    #[derive(Clone)]
    struct Spot {
        unclear: &'static str,
        may_be: &'static [&'static str],
    }
    const ROLE: &[&str] = &["A", "B", "C"];
    const KIND: &[&str] = &["work", "settlement", "decision"];
    const WHO: &[&str] = &["Ann", "Bo", "Cy"];
    const WHAT: &[&str] = &["person", "expert"];
    const MORE: &[&str] = &[
        "",
        "@when \"risk = low\"",
        "@when \"risk = high\"",
        "@requires \"person\"",
        "@requires \"person\"",
        "@reviews \"s0\"",
    ];
    let (mut n, mut seen) = (11u64, [0usize; 3]);
    let mut next = |most: usize| {
        n = n
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (n >> 33) as usize % most
    };
    for _ in 0..2_500 {
        // The model as a flat list of words: three for each of three steps, then three for each actor.
        let actors = 2 + next(3);
        let kinds: Vec<Spot> = (0..9 + actors * 3)
            .map(|i| match (i < 9, i % 3) {
                (true, 0) => Spot {
                    unclear: "TBD",
                    may_be: ROLE,
                },
                (true, 1) => Spot {
                    unclear: "nonsense",
                    may_be: KIND,
                },
                (true, _) => Spot {
                    unclear: [
                        "@when \"a b\"",
                        "@when [\"risk = low\"]",
                        "@requires \"robot\"",
                    ][next(3)],
                    may_be: MORE,
                },
                (false, 0) => Spot {
                    unclear: ["", "b", "Nobody"][next(3)],
                    may_be: ROLE,
                },
                (false, 1) => Spot {
                    unclear: ["", " "][next(2)],
                    may_be: WHO,
                },
                (false, _) => Spot {
                    unclear: ["", "Person", "institution"][next(3)],
                    may_be: WHAT,
                },
            })
            .collect();
        let mut words: Vec<&str> = kinds
            .iter()
            .enumerate()
            .map(|(i, k)| match i {
                1 => "work",
                4 => "settlement",
                _ if i < 9 && i % 3 == 2 && next(2) == 0 => "",
                _ => k.may_be[next(k.may_be.len())],
            })
            .collect();
        words[2] = if words[2].contains("s0") {
            ""
        } else {
            words[2]
        };
        let mut holes: Vec<usize> = (0..1 + next(3)).map(|_| next(words.len())).collect();
        holes.sort_unstable();
        holes.dedup();
        // D does nothing and is only kept apart.
        let apart: &[(&str, &str)] =
            [&[("B", "C")][..], &[("B", "D")], &[("A", "D"), ("D", "C")]][next(3)];
        let answers = |w: &[&str]| {
            let steps: Vec<Row> = ["s0", "s1", "s2"]
                .iter()
                .enumerate()
                .map(|(i, id)| (*id, w[i * 3], w[i * 3 + 1], w[i * 3 + 2]))
                .collect();
            let people: Vec<_> = w[9..].chunks(3).map(|a| (a[0], a[1], a[2])).collect();
            assignment_checks(&graph(&steps, apart, &people)).unwrap()
        };
        let mut unclear = words.clone();
        for h in &holes {
            unclear[*h] = kinds[*h].unclear;
        }
        let firm = answers(&unclear);
        firm.iter().for_each(|c| seen[c.verdict as usize] += 1);
        if firm.iter().all(|c| c.verdict == Verdict::Open) {
            continue;
        }
        let ways: usize = holes.iter().map(|h| kinds[*h].may_be.len()).product();
        for way in 0..ways {
            let (mut filled, mut rest) = (unclear.clone(), way);
            for h in &holes {
                let may = kinds[*h].may_be;
                filled[*h] = may[rest % may.len()];
                rest /= may.len();
            }
            if filled[2].contains("s0") {
                continue; // A step cannot review itself.
            }
            // Somebody is named for a role that nobody was named for.
            if let Some(role) = ["A", "B", "C", "D"]
                .into_iter()
                .filter(|r| !filled[9..].chunks(3).any(|a| a[0] == *r))
                .nth(next(4))
            {
                filled.extend([role, WHO[next(3)], "person"]);
            }
            let then = answers(&filled);
            for c in firm.iter().filter(|c| c.verdict != Verdict::Open) {
                let now = then.iter().find(|t| t.step == c.step).map(|t| t.verdict);
                assert_eq!(
                    now,
                    Some(c.verdict),
                    "{} of {unclear:?} filled in as {filled:?}",
                    c.step
                );
            }
        }
    }
    assert!(
        seen[Verdict::Broken as usize] > 20 && seen[Verdict::Open as usize] > 20,
        "{seen:?}"
    );
}

/// Two steps under one name, a role that is not declared, and anything else that blocks: nothing firm is said about any step.
#[test]
fn a_model_that_is_blocked_for_another_reason_says_nothing_firm() {
    let twice = [
        ("make", "A", "work", "@when \"risk = low\""),
        ("close", "A", "settlement", "@when \"risk = high\""),
        ("close", "B", "settlement", "@when \"risk = low\""),
    ];
    let undeclared = [
        ("make", "TBD", "work", ""),
        ("close", "TBD", "settlement", ""),
    ];
    for (steps, code) in [
        (&twice[..], "STEP_TWICE"),
        (&undeclared[..], "UNKNOWN_ROLE"),
    ] {
        let g = graph(steps, &[], &[("A", "Ann", "person"), ("B", "Bo", "person")]);
        let all = assignment_checks(&g).unwrap();
        assert!(
            all.iter()
                .all(|c| c.verdict == Verdict::Open && c.because.contains(code)),
            "{all:?}"
        );
        assert!(blocks(&g).iter().all(|b| b == code), "{:?}", blocks(&g));
    }
    // To review one's own step is clear, and stays a firm no.
    let g = graph(
        &[WORK, ("check", "A", "review", "@reviews \"make\"")],
        &[],
        &[],
    );
    assert_eq!(verdict(&g, "check"), Verdict::Broken);
}

/// What the parser drops nobody can find unclear, so a second annotation of one name is refused on every declaration that has them.
#[test]
fn an_annotation_that_is_written_twice_is_refused() {
    let flow = |more: &str| {
        format!("entity \"U\"\nresource \"R\"\nflow \"R\"\n @interaction \"close\"\n @performed_by \"A\"\n {more}\n from \"U\" to \"U\"\n quantity 1\n")
    };
    parse_to_graph(&flow("@kind \"work\"")).unwrap();
    for more in [
        "@performed_by \"B\"",
        "@Performed_By \"B\"",
        "@interaction \"other\"",
    ] {
        let e = parse_to_graph(&flow(more)).unwrap_err().to_string();
        assert!(e.contains("Duplicate annotation"), "{more}: {e}");
    }
}
