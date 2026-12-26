//! Institution projection: what is carried, what is refused, and that nothing is filled in.

#![cfg(feature = "cli")]

use domainforge_core::concept_id::ConceptId;
use domainforge_core::parse_to_graph;
use domainforge_core::projection::institution::{
    project_institution_in_memory, EVENT_MAP_FILE, INSTITUTION_FILE,
};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const WORLD: &str =
    "world:plant-quality@sha256:0000000000000000000000000000000000000000000000000000000000000000";

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/institution/plant-quality.sea")
}

fn project(source: &str) -> (Value, Value) {
    let graph = parse_to_graph(source).expect("the model parses");
    let files = project_institution_in_memory(&graph, WORLD).expect("the model projects");
    let read = |name: &str| serde_json::from_str(&files[name]).expect("JSON");
    (read(INSTITUTION_FILE), read(EVENT_MAP_FILE))
}

fn plant(change: impl Fn(String) -> String) -> Value {
    project(&change(std::fs::read_to_string(fixture()).unwrap())).0
}

fn blocking(institution: &Value) -> Vec<&str> {
    let gaps = institution["gaps"].as_array().unwrap();
    gaps.iter()
        .filter(|g| g["blocks"] == true)
        .map(|g| g["code"].as_str().unwrap())
        .collect()
}

fn role<'a>(institution: &'a Value, name: &str) -> &'a Value {
    let roles = institution["roles"].as_array().unwrap();
    roles.iter().find(|r| r["name"] == name).expect("the role")
}

#[test]
fn carries_who_does_what_and_binds_nobody() {
    let plant = plant(|s| s);
    assert_eq!(blocking(&plant), Vec::<&str>::new());
    assert_eq!(plant["status"], "proposed");
    assert_eq!(plant["world_ref"], WORLD);
    let roles = plant["roles"].as_array().unwrap();
    assert!(roles.iter().all(|r| r["binding"].is_null()));
    assert_eq!(
        role(&plant, "QualityManager")["may_be"],
        serde_json::json!(["person"])
    );
    assert_eq!(
        role(&plant, "QualityManager")["reviews"],
        serde_json::json!(["approve"])
    );
    // Kept apart by the rule from the inspector, and by the review from the manager.
    assert_eq!(
        role(&plant, "QualityEngineer")["independent_of"],
        serde_json::json!(["Inspector", "QualityManager"])
    );
    // The case record has a key, so it is not a part of the organization.
    let units: Vec<_> = plant["units"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| &u["name"])
        .collect();
    assert_eq!(units, ["Operations", "Quality"]);
}

#[test]
fn the_event_map_can_be_recomputed_by_a_receiver() {
    let (_, events) = project(&std::fs::read_to_string(fixture()).unwrap());
    for row in ["operations", "concepts"]
        .iter()
        .flat_map(|k| events[*k].as_array().unwrap())
    {
        let semantic_ref = row["semantic_ref"].as_str().unwrap();
        let (ns, name) = semantic_ref.split_once("::").unwrap();
        let key = format!("concept:{}", ConceptId::from_concept(ns, name));
        assert_eq!(row["declaration_key"], key.as_str(), "{semantic_ref}");
    }
}

#[test]
fn what_the_model_does_not_settle_blocks_and_is_never_filled_in() {
    let cases: [(&str, &str, &str); 9] = [
        ("    @performed_by \"Inspector\"\n", "", "STEP_WITHOUT_ROLE"),
        (
            "@performed_by \"Inspector\"",
            "@performed_by \"Ghost\"",
            "UNKNOWN_ROLE",
        ),
        (
            "@after [\"report\"]",
            "@after [\"nothing\"]",
            "UNKNOWN_STEP",
        ),
        (
            "@after [\"report\"]",
            "@after [\"approve\"]",
            "STEPS_WAIT_ON_EACH_OTHER",
        ),
        (
            "@performed_by \"QualityManager\"",
            "@performed_by \"QualityEngineer\"",
            "SELF_REVIEW",
        ),
        (
            "@basis \"inferred\"",
            "@basis \"unknown\"",
            "STEP_NOT_ESTABLISHED",
        ),
        (
            "    @source [\"SOP-1#2.2\"]\n",
            "",
            "DECLARED_WITHOUT_SOURCE",
        ),
        ("risk = high", "it feels risky", "UNREADABLE_CONDITION"),
        (
            "@requires \"person\"",
            "@requires \"wizard\"",
            "UNKNOWN_REQUIREMENT",
        ),
    ];
    for (from, to, code) in cases {
        let changed = plant(|s| {
            assert!(s.contains(from), "the fixture still has {from:?}");
            s.replacen(from, to, 1)
        });
        assert!(
            blocking(&changed).contains(&code),
            "{code}: {}",
            changed["gaps"]
        );
    }
}

#[test]
fn a_model_without_steps_cannot_become_an_institution() {
    let (institution, _) = project("@namespace \"empty\"\nentity \"Unit\"\nrole \"Someone\"\n");
    assert!(blocking(&institution).contains(&"NO_STEPS"));
}

#[test]
fn the_command_is_deterministic_and_the_world_moves_with_the_meaning() {
    let dir = tempfile::tempdir().unwrap();
    let run = |model: &Path, out: &str| {
        let out = dir.path().join(out);
        let done = Command::new(env!("CARGO_BIN_EXE_domainforge"))
            .args(["project", "--format", "institution"])
            .args([model, &out])
            .output()
            .unwrap();
        assert!(
            done.status.success(),
            "{}",
            String::from_utf8_lossy(&done.stderr)
        );
        std::fs::read_to_string(out.join(INSTITUTION_FILE)).unwrap()
    };
    let first = run(&fixture(), "a");
    assert_eq!(first, run(&fixture(), "b"));
    let changed = dir.path().join("changed.sea");
    let source = std::fs::read_to_string(fixture()).unwrap();
    std::fs::write(
        &changed,
        source.replace("@within_minutes 240", "@within_minutes 60"),
    )
    .unwrap();
    let world = |text: &str| {
        serde_json::from_str::<Value>(text).unwrap()["world_ref"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert!(world(&first).starts_with("world:plant-quality@sha256:"));
    assert_ne!(world(&first), world(&run(&changed, "c")));
}
