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
    for role in ["A", "B", "C", "D"] {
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
    assert_eq!(verdict(&with(low, high), "close"), Verdict::Holds);
    for (a, b) in [(low, ""), (low, low), (low, "@when \"size > 3\"")] {
        assert_eq!(verdict(&with(a, b), "close"), Verdict::Broken, "{a} {b}");
    }
    for (a, b) in [
        ("@when \"n = 1\"", "@when \"n = 1.0\""),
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
