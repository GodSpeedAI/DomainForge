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
const PIN: &str = "9c6ee8b0c2ebfaa7e35358f7365b99d271d15391e5317475aaa9215a3d41aeb0";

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

/// Project a copy of the model that lies in `folder`; the world is taken out, because it also names the program's version.
fn projected(folder: &Path) -> (String, [String; 2]) {
    std::fs::create_dir_all(folder).unwrap();
    let model = folder.join("organization.sea");
    std::fs::copy(home().join("organization.sea"), &model).unwrap();
    let out = folder.join("out");
    let run = Command::new(env!("CARGO_BIN_EXE_domainforge"))
        .args(["project", "--format", "institution", "--world-name"])
        .args([
            Path::new("conformance-organization"),
            model.as_path(),
            out.as_path(),
        ])
        .output()
        .unwrap();
    assert!(run.status.success(), "{run:?}");
    let made = ["institution.json", "event-map.json"]
        .map(|name| std::fs::read_to_string(out.join(name)).unwrap());
    let world: Value = serde_json::from_str(&made[0]).unwrap();
    let world = world["world_ref"].as_str().unwrap().to_string();
    (
        world.clone(),
        made.map(|text| text.replace(&world, "WORLD")),
    )
}

#[test]
fn the_command_still_makes_exactly_these_files() {
    let dir = tempfile::tempdir().unwrap();
    let (_, made) = projected(dir.path());
    let world = read("readings.json")["world"]["world_ref"].clone();
    for (made, name) in made.iter().zip(["institution.json", "event-map.json"]) {
        let kept = text(name).replace(world.as_str().unwrap(), "WORLD");
        assert_eq!(*made, kept, "{name}");
    }
}

#[test]
fn an_organization_is_the_same_world_wherever_its_folder_lies() {
    let dir = tempfile::tempdir().unwrap();
    let registry = "version = 1\ndefault_namespace = \"default\"\n\n[[namespaces]]\nnamespace = \"conformance-organization\"\npatterns = [\"**/*.sea\"]\n";
    let mut worlds = Vec::new();
    for place in ["here", "somewhere/else"] {
        let plain = dir.path().join("plain").join(place);
        let listed = dir.path().join("listed").join(place);
        std::fs::create_dir_all(&listed).unwrap();
        std::fs::write(listed.join(".sea-registry.toml"), registry).unwrap();
        worlds.push((projected(&plain).0, projected(&listed).0));
    }
    assert_eq!(worlds[0], worlds[1]);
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
