//! One organization, read the same way by DomainForge, SEA-Forge, Horizon and Workbench.
//!
//! `fixtures/institution/conformance` is the shared fixture. The other repositories hold an exact copy and test their own
//! code against `readings.json`, which was written by hand from the text. After a deliberate change: project again, run
//! `scripts/institution_conformance.py seal`, then `copy` it to the others.

#![cfg(feature = "cli")]

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The same value stands in every repository's test.
const PIN: &str = "eb3950d807045cb36524f8092627856a4564c6f862406523ed0689f8d706cfce";

fn home() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/institution/conformance")
}
fn text(name: &str) -> String {
    std::fs::read_to_string(home().join(name)).expect(name)
}
fn read(name: &str) -> Value {
    serde_json::from_str(&text(name)).expect(name)
}
fn sha256(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}
fn named<'a>(list: &'a Value, key: &str, name: &Value) -> &'a Value {
    let mut all = list.as_array().unwrap().iter();
    all.find(|x| x[key] == *name).expect("listed")
}

#[test]
fn the_fixture_is_the_pinned_one() {
    let sums = text("SHA256SUMS");
    assert_eq!(sha256(sums.as_bytes()), PIN);
    for line in sums.lines() {
        let (digest, name) = line.split_once("  ").unwrap();
        assert_eq!(sha256(text(name).as_bytes()), digest, "{name}");
    }
}

#[test]
fn the_command_still_makes_exactly_these_files() {
    let out = tempfile::tempdir().unwrap();
    let run = Command::new(env!("CARGO_BIN_EXE_domainforge"))
        .args(["project", "--format", "institution", "--world-name"])
        .arg("conformance-organization")
        .arg(home().join("organization.sea"))
        .arg(out.path())
        .output()
        .unwrap();
    assert!(run.status.success(), "{run:?}");
    for name in ["institution.json", "event-map.json"] {
        let made = std::fs::read_to_string(out.path().join(name)).unwrap();
        assert_eq!(made, text(name), "{name}");
    }
}

#[test]
fn the_projection_says_what_a_person_reads_in_the_text() {
    let (made, map, readings) = (
        read("institution.json"),
        read("event-map.json"),
        read("readings.json"),
    );
    assert_eq!(made["world_ref"], readings["world"]["world_ref"]);
    assert_eq!(map["world_ref"], readings["world"]["world_ref"]);
    assert_eq!(made["namespace"], readings["world"]["namespace"]);

    let steps = readings["steps"].as_array().unwrap();
    assert_eq!(made["interactions"].as_array().unwrap().len(), steps.len());
    for step in steps {
        let i = named(&made["interactions"], "id", &step["id"]);
        let said = json!([
            i["performed_by"],
            i["kind"],
            i["after"],
            i["reviews"],
            i["when"],
            i["requires_person"]
        ]);
        let expected = json!([
            step["role"],
            step["kind"],
            step["waits_for"],
            step["checks"],
            step["when"],
            step["needs_person"]
        ]);
        assert_eq!(said, expected, "{}", step["id"]);
    }

    let apart: Vec<&Value> = made["policies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| &p["separates"])
        .filter(|s| !s.is_null())
        .collect();
    assert_eq!(json!(apart), readings["kept_apart"]);
    for pair in readings["kept_apart"].as_array().unwrap() {
        let role = named(&made["roles"], "name", &pair[0]);
        assert_eq!(role["independent_of"], json!([pair[1]]));
    }
    for idle in readings["roles_without_work"].as_array().unwrap() {
        assert_eq!(named(&made["roles"], "name", idle)["performs"], json!([]));
        assert_eq!(
            named(&made["gaps"], "element", idle)["code"],
            "ROLE_WITHOUT_WORK"
        );
    }
    let rows = readings["records"].as_array().unwrap();
    assert_eq!(map["operations"].as_array().unwrap().len(), rows.len());
    for row in rows {
        let found = named(&map["operations"], "operation", &row["operation"]);
        assert_eq!(found["semantic_ref"], row["semantic_ref"]);
        assert_eq!(found["declaration_key"], row["declaration_key"]);
    }
}

#[test]
fn a_condition_is_accepted_exactly_when_every_component_can_read_it() {
    use domainforge_core::projection::institution::readable_condition;
    let readings = read("readings.json");
    for row in readings["conditions"].as_array().unwrap() {
        assert!(readable_condition(row["when"].as_str().unwrap()), "{row}");
    }
    for text in readings["unreadable_conditions"].as_array().unwrap() {
        assert!(!readable_condition(text.as_str().unwrap()), "{text}");
    }
}
