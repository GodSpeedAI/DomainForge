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
const PIN: &str = "da12b9934240467a7b288f2fe26530e4c030b6c985494b180ad2a35368a82b8a";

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

    // TWIN-1 + CONF-2: verify all 12 organizational kinds (actors, relations, roles, teams/units,
    // duties, commitments, authority, resources, capacities, dependencies, processes, evidence rules)
    // come from the checked .sea model.
    for actor in readings["actors"].as_array().unwrap() {
        let found = named(&made["actors"], "id", &actor["id"]);
        assert_eq!(found["role"], actor["role"]);
        assert_eq!(found["unit"], actor["unit"]);
        assert_eq!(found["substrate"], actor["substrate"]);
    }
    for rel in readings["relations"].as_array().unwrap() {
        let found = named(&made["relations"], "name", &rel["name"]);
        assert_eq!(found["from"], rel["from"]);
        assert_eq!(found["to"], rel["to"]);
        assert_eq!(found["kind"], rel["kind"]);
        assert_eq!(found["via"], rel["via"], "relation via for {}", rel["name"]);
    }
    let projected_resources: Vec<&str> = made["resources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["name"].as_str().unwrap())
        .collect();
    let expected_resources: Vec<&str> = readings["resources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r.as_str().unwrap())
        .collect();
    assert_eq!(projected_resources, expected_resources);
    for cap in readings["capacities"].as_array().unwrap() {
        let found = named(&made["capacities"], "id", &cap["id"]);
        assert_eq!(found["resource"], cap["resource"]);
        assert_eq!(found["holder"], cap["holder"]);
        assert_eq!(found["amount"].as_f64(), cap["amount"].as_f64());
    }
    for duty in readings["duties"].as_array().unwrap() {
        let found = named(&made["duties"], "id", &duty["id"]);
        assert_eq!(found["unit"], duty["unit"]);
        assert_eq!(found["owner"], duty["owner"]);
        assert_eq!(found["serves"], duty["serves"]);
        assert_eq!(found["watch"], duty["watch"]);
    }
    let projected_commitments: Vec<&str> = made["commitments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].as_str().unwrap())
        .collect();
    let expected_commitments: Vec<&str> = readings["commitments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap())
        .collect();
    assert_eq!(projected_commitments, expected_commitments);
    let projected_evidence: Vec<&str> = made["evidence_rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["interaction"].as_str().unwrap())
        .collect();
    let expected_evidence: Vec<&str> = readings["evidence_rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e.as_str().unwrap())
        .collect();
    assert_eq!(projected_evidence, expected_evidence);
    for i in made["interactions"].as_array().unwrap() {
        assert!(
            i["evidence"].as_str().is_some_and(|s| !s.trim().is_empty()),
            "every interaction carries a non-null evidence rule: {i}"
        );
    }
}

#[test]
fn an_invalid_sea_model_is_refused_by_institution_projection() {
    let dir = tempfile::tempdir().unwrap();
    let bad = dir.path().join("broken.sea");
    std::fs::write(
        &bad,
        "@namespace \"broken\"\nentity \"Broken\" {\n  not valid syntax !!\n",
    )
    .unwrap();
    let out = dir.path().join("out");
    let run = Command::new(env!("CARGO_BIN_EXE_domainforge"))
        .args(["project", "--format", "institution", "--world-name"])
        .args([Path::new("broken"), bad.as_path(), out.as_path()])
        .output()
        .unwrap();
    assert!(
        !run.status.success(),
        "invalid .sea source must be refused with non-zero exit"
    );
    assert!(
        !out.join("institution.json").exists(),
        "invalid .sea source must not emit institution.json"
    );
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

#[test]
fn institution_projection_preserves_metadata_cross_ns_relations_dual_flows_and_rejects_bad_refs() {
    use domainforge_core::concept_id::ConceptId;
    use domainforge_core::graph::Graph;
    use domainforge_core::primitives::{Entity, Resource, Role};
    use domainforge_core::projection::institution::project_institution_in_memory;
    use domainforge_core::units::{Dimension, Unit};

    // 1. Canonical instance declaration_key and reserved metadata cannot be overwritten by untyped fields.
    let made = read("institution.json");
    let clerk = named(&made["actors"], "id", &json!("clerk_front"));
    assert_eq!(
        clerk["declaration_key"],
        json!(format!(
            "concept:{}",
            ConceptId::from_concept("conformance-organization", "Actor:clerk_front")
        ))
    );

    // 2. Dual @interaction + @relation flow, cross-namespace resource_namespace, metadata overwrite protection,
    //    and non-string Actor.role / StandingDuty.owner / ResourceCapacity.resource blocking gaps.
    let dir = tempfile::tempdir().unwrap();
    let sea_path = dir.path().join("edge_cases.sea");
    std::fs::write(
        &sea_path,
        r#"@namespace "own"
entity "TeamA"
entity "TeamB"
resource "Part"
role "Maker"
entity "Actor"
entity "StandingDuty"
entity "ResourceCapacity"
instance bad_actor of "Actor" {
  role: 7,
  declaration_key: "wrong",
  semantic_ref: "other::Thing",
  id: "wrong-id"
}
instance bad_duty of "StandingDuty" {
  owner: 42
}
instance bad_cap of "ResourceCapacity" {
  resource: true
}
flow "Part"
  @interaction "ship"
  @performed_by "Maker"
  @kind "work"
  @relation "drives_demand"
  from "TeamA" to "TeamB"
  quantity 1
"#,
    )
    .unwrap();
    let out = dir.path().join("out");
    let run = Command::new(env!("CARGO_BIN_EXE_domainforge"))
        .args(["project", "--format", "institution", "--world-name"])
        .args([Path::new("edge-cases"), sea_path.as_path(), out.as_path()])
        .output()
        .unwrap();
    assert!(run.status.success(), "{run:?}");
    let projected: Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("institution.json")).unwrap())
            .unwrap();
    assert_eq!(projected["interactions"].as_array().unwrap().len(), 1);
    assert_eq!(projected["relations"].as_array().unwrap().len(), 1);
    assert_eq!(projected["not_carried"]["flows_without_interaction"], 0);
    let bad_actor = named(&projected["actors"], "id", &json!("bad_actor"));
    assert_eq!(bad_actor["semantic_ref"], json!("own::bad_actor"));
    assert_eq!(
        bad_actor["declaration_key"],
        json!(format!(
            "concept:{}",
            ConceptId::from_concept("own", "Actor:bad_actor")
        ))
    );
    let gaps = projected["gaps"].as_array().unwrap();
    assert!(gaps
        .iter()
        .any(|g| g["blocks"] == true && g["element"] == "bad_actor"));
    assert!(gaps
        .iter()
        .any(|g| g["blocks"] == true && g["element"] == "bad_duty"));
    assert!(gaps
        .iter()
        .any(|g| g["blocks"] == true && g["element"] == "bad_cap"));

    // 3. Cross-namespace resource in a causal @relation flow uses flow.resource_namespace.
    let mut g = Graph::new();
    let a = Entity::new_with_namespace("TeamA", "own");
    let b = Entity::new_with_namespace("TeamB", "own");
    let part = Resource::new_with_namespace(
        "Part",
        Unit::new(
            "units",
            "units",
            Dimension::Count,
            rust_decimal::Decimal::ONE,
            "units",
        ),
        "shared",
    );
    let role = Role::new_with_namespace("Maker", "own");
    let (a_id, b_id, part_id) = (a.id().clone(), b.id().clone(), part.id().clone());
    g.add_entity(a).unwrap();
    g.add_entity(b).unwrap();
    g.add_resource(part).unwrap();
    g.add_role(role).unwrap();
    let mut flow = domainforge_core::primitives::Flow::new_with_namespace(
        part_id,
        a_id,
        b_id,
        rust_decimal::Decimal::ONE,
        "own",
    );
    flow.set_attribute("relation", json!("feeds"));
    g.add_flow(flow).unwrap();
    let mem = project_institution_in_memory(&g, "world:cross@sha256:0").unwrap();
    let cross: Value = serde_json::from_str(&mem["institution.json"]).unwrap();
    assert_eq!(cross["relations"][0]["semantic_ref"], json!("shared::Part"));

    // 4. Missing role/owner/resource fields, duplicate resource names across namespaces, and dangling RelationType refs emit blocking gaps.
    let missing_dir = tempfile::tempdir().unwrap();
    let missing_sea = missing_dir.path().join("missing_refs.sea");
    std::fs::write(
        &missing_sea,
        r#"@namespace "miss"
entity "Actor"
entity "StandingDuty"
entity "ResourceCapacity"
instance no_role of "Actor" {
  unit: "Front"
}
instance no_owner of "StandingDuty" {
  unit: "Front"
}
instance no_resource of "ResourceCapacity" {
  amount: 3
}
"#,
    )
    .unwrap();
    let missing_out = missing_dir.path().join("out");
    let run_miss = Command::new(env!("CARGO_BIN_EXE_domainforge"))
        .args(["project", "--format", "institution", "--world-name"])
        .args([
            Path::new("missing-refs"),
            missing_sea.as_path(),
            missing_out.as_path(),
        ])
        .output()
        .unwrap();
    assert!(run_miss.status.success(), "{run_miss:?}");
    let miss_json: Value = serde_json::from_str(
        &std::fs::read_to_string(missing_out.join("institution.json")).unwrap(),
    )
    .unwrap();
    let miss_gaps = miss_json["gaps"].as_array().unwrap();
    assert!(miss_gaps
        .iter()
        .any(|g| g["blocks"] == true && g["element"] == "no_role"));
    assert!(miss_gaps
        .iter()
        .any(|g| g["blocks"] == true && g["element"] == "no_owner"));
    assert!(miss_gaps
        .iter()
        .any(|g| g["blocks"] == true && g["element"] == "no_resource"));

    let mut dup_g = Graph::new();
    let part_a = Resource::new_with_namespace(
        "Part",
        Unit::new(
            "units",
            "units",
            Dimension::Count,
            rust_decimal::Decimal::ONE,
            "units",
        ),
        "ns_a",
    );
    let part_b = Resource::new_with_namespace(
        "Part",
        Unit::new(
            "units",
            "units",
            Dimension::Count,
            rust_decimal::Decimal::ONE,
            "units",
        ),
        "ns_b",
    );
    dup_g.add_resource(part_a).unwrap();
    dup_g.add_resource(part_b).unwrap();
    let bad_role_a = domainforge_core::concept_id::ConceptId::from_concept("ns_a", "GhostA");
    let bad_role_b = domainforge_core::concept_id::ConceptId::from_concept("ns_a", "GhostB");
    let bad_via = domainforge_core::concept_id::ConceptId::from_concept("ns_a", "GhostResource");
    let dangling_rel = domainforge_core::primitives::RelationType::new(
        "DanglingRel",
        "ns_a",
        bad_role_a,
        "uses",
        bad_role_b,
        Some(bad_via),
    );
    dup_g.add_relation_type(dangling_rel).unwrap();
    let dup_mem = project_institution_in_memory(&dup_g, "world:dup@sha256:0").unwrap();
    let dup_json: Value = serde_json::from_str(&dup_mem["institution.json"]).unwrap();
    let dup_gaps = dup_json["gaps"].as_array().unwrap();
    assert!(dup_gaps
        .iter()
        .any(|g| g["blocks"] == true && g["code"] == "NAME_TWICE" && g["element"] == "Part"));
    assert!(dup_gaps.iter().any(|g| g["blocks"] == true
        && g["code"] == "UNKNOWN_ROLE"
        && g["element"] == "DanglingRel"));
    assert!(dup_gaps.iter().any(|g| g["blocks"] == true
        && g["code"] == "UNKNOWN_RESOURCE"
        && g["element"] == "DanglingRel"));
}

#[test]
fn commitment_instances_validate_owner_and_interaction_references() {
    use domainforge_core::graph::Graph;
    use domainforge_core::primitives::{Entity, Flow, Instance, Resource, Role};
    use domainforge_core::projection::institution::project_institution_in_memory;
    use domainforge_core::units::{Dimension, Unit};

    // Valid conformance fixture has zero blocking gaps on commitments.
    let valid = read("institution.json");
    let valid_gaps = valid["gaps"].as_array().unwrap();
    assert!(
        !valid_gaps.iter().any(|g| g["blocks"] == true
            && matches!(
                g["code"].as_str(),
                Some("UNKNOWN_INTERACTION" | "AMBIGUOUS_INTERACTION" | "UNKNOWN_ROLE")
            )),
        "valid organization.sea must have no blocking commitment gaps: {valid_gaps:?}"
    );

    // Negative CLI cases: unknown, missing, and non-string interaction/owner references.
    let dir = tempfile::tempdir().unwrap();
    let bad_sea = dir.path().join("bad_commitments.sea");
    std::fs::write(
        &bad_sea,
        r#"@namespace "badc"
entity "Commitment"
entity "Bench"
resource "Piece"
role "Manager"
flow "Piece"
  @interaction "close"
  @performed_by "Manager"
  @kind "settlement"
  from "Bench" to "Bench"
  quantity 1

instance bad_interaction of "Commitment" {
  interaction: "renamed_step",
  owner: "Manager"
}
instance missing_interaction of "Commitment" {
  owner: "Manager"
}
instance non_string_interaction of "Commitment" {
  interaction: 42,
  owner: "Manager"
}
instance bad_owner of "Commitment" {
  interaction: "close",
  owner: "GhostRole"
}
instance missing_owner of "Commitment" {
  interaction: "close"
}
instance non_string_owner of "Commitment" {
  interaction: "close",
  owner: 99
}
"#,
    )
    .unwrap();
    let out = dir.path().join("out");
    let run = Command::new(env!("CARGO_BIN_EXE_domainforge"))
        .args(["project", "--format", "institution", "--world-name"])
        .args([
            Path::new("bad-commitments"),
            bad_sea.as_path(),
            out.as_path(),
        ])
        .output()
        .unwrap();
    assert!(run.status.success(), "{run:?}");
    let doc: Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("institution.json")).unwrap())
            .unwrap();
    let gaps = doc["gaps"].as_array().unwrap();
    for elem in [
        "bad_interaction",
        "missing_interaction",
        "non_string_interaction",
    ] {
        assert!(
            gaps.iter().any(|g| g["blocks"] == true
                && g["code"] == "UNKNOWN_INTERACTION"
                && g["element"] == elem),
            "expected blocking UNKNOWN_INTERACTION gap for {elem}, got: {gaps:?}"
        );
    }
    for elem in ["bad_owner", "missing_owner", "non_string_owner"] {
        assert!(
            gaps.iter().any(|g| g["blocks"] == true
                && g["code"] == "UNKNOWN_ROLE"
                && g["element"] == elem),
            "expected blocking UNKNOWN_ROLE gap for {elem}, got: {gaps:?}"
        );
    }

    // Ambiguous interaction ID matching two projected steps across namespaces.
    let mut g = Graph::new();
    let ent_a = Entity::new_with_namespace("BenchA", "ns_a");
    let ent_b = Entity::new_with_namespace("BenchB", "ns_b");
    let comm_ent = Entity::new_with_namespace("Commitment", "ns_a");
    let role = Role::new_with_namespace("Manager", "ns_a");
    let res = Resource::new_with_namespace(
        "Piece",
        Unit::new(
            "units",
            "Units",
            Dimension::Count,
            rust_decimal::Decimal::ONE,
            "units",
        ),
        "ns_a",
    );
    let (a_id, b_id, res_id) = (ent_a.id().clone(), ent_b.id().clone(), res.id().clone());
    g.add_entity(ent_a).unwrap();
    g.add_entity(ent_b).unwrap();
    g.add_entity(comm_ent).unwrap();
    g.add_role(role).unwrap();
    g.add_resource(res).unwrap();
    for (ns, ent_id) in [("ns_a", a_id), ("ns_b", b_id)] {
        let mut f = Flow::new_with_namespace(
            res_id.clone(),
            ent_id.clone(),
            ent_id,
            rust_decimal::Decimal::ONE,
            ns,
        );
        f.set_attribute("interaction", json!("close"));
        f.set_attribute("performed_by", json!("Manager"));
        f.set_attribute("kind", json!("settlement"));
        g.add_flow(f).unwrap();
    }
    let mut ambig = Instance::new_with_namespace("ambig_sla", "Commitment", "ns_a");
    ambig.set_field("interaction", json!("close"));
    ambig.set_field("owner", json!("Manager"));
    g.add_entity_instance(ambig).unwrap();

    let mem = project_institution_in_memory(&g, "world:ambig@sha256:0").unwrap();
    let ambig_doc: Value = serde_json::from_str(&mem["institution.json"]).unwrap();
    let ambig_gaps = ambig_doc["gaps"].as_array().unwrap();
    assert!(
        ambig_gaps.iter().any(|g| g["blocks"] == true
            && g["code"] == "AMBIGUOUS_INTERACTION"
            && g["element"] == "ambig_sla"),
        "expected blocking AMBIGUOUS_INTERACTION gap for ambig_sla, got: {ambig_gaps:?}"
    );
}
