//! `domain-cognate`: a Cognate application that enforces the model's policies, or no output.

use domainforge_core::parser::parse_to_graph;
use domainforge_core::projection::domain::cognate;
use domainforge_core::projection::sink::ArtifactSink;
use std::path::Path;
use std::process::Command;

const REFUND: &str = r#"@namespace "refunds"
@version "0.1.0"
Entity "Customer"
Entity "Order"
Role "Support agent"
Role "Approver"
Role "Customer"
Dimension "Currency"
Unit "USD" of "Currency" factor 1 base "USD"
Resource "Money" USD
Flow "Money" from "Order" to "Customer" quantity 50
Relation "Refund approval"
    subject: "Approver"
    predicate: "approves"
    object: "Customer"
    via: flow "Money"
Policy refund_over_50_needs_approval as:
    forall f in flows: (f.quantity <= 50 or exists r in relations: (r.predicate = "approves"))
"#;

fn project(source: &str, dir: &Path) -> Result<Vec<String>, String> {
    let graph = parse_to_graph(source).expect("model parses");
    cognate::emit(&graph, source, &mut ArtifactSink::Dir(dir))
}

fn read(dir: &Path, rel: &str) -> String {
    std::fs::read_to_string(dir.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

#[track_caller]
fn refused(source: &str, expected: &str) {
    let dir = tempfile::tempdir().unwrap();
    let error = project(source, dir.path()).expect_err("projection must refuse");
    assert!(error.contains(expected), "{error}");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn capabilities_carry_the_semantic_ids_and_the_policy_threshold() {
    let dir = tempfile::tempdir().unwrap();
    project(REFUND, dir.path()).unwrap();
    let model = read(dir.path(), "src/generated/model.ts");
    assert!(model.contains(r#""entity.order.lookup""#), "{model}");
    assert!(model.contains("refunds::flow(refunds::Money|refunds::Order|refunds::Customer)"));
    assert!(model.contains(
        r#"{ policy: "refund_over_50_needs_approval", limit: 50, inclusive: true, otherwise: "approval" }"#
    ));
    assert_eq!(read(dir.path(), "src/generated/model.sea"), REFUND);
}

#[test]
fn regeneration_is_deterministic_and_keeps_owned_files() {
    let dir = tempfile::tempdir().unwrap();
    project(REFUND, dir.path()).unwrap();
    let first = read(dir.path(), "src/generated/model.ts");
    for owned in ["src/host.ts", "package.json", "tsconfig.json"] {
        std::fs::write(dir.path().join(owned), "mine").unwrap();
    }
    project(REFUND, dir.path()).unwrap();
    assert_eq!(read(dir.path(), "src/generated/model.ts"), first);

    project(&REFUND.replace("<= 50", "<= 20"), dir.path()).unwrap();
    assert!(read(dir.path(), "src/generated/model.ts").contains("limit: 20"));
    for owned in ["src/host.ts", "package.json", "tsconfig.json"] {
        assert_eq!(read(dir.path(), owned), "mine", "{owned}");
    }
}

#[test]
fn a_model_without_approval_or_policy_asks_for_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let source = REFUND.split("Relation").next().unwrap();
    project(source, dir.path()).unwrap();
    assert!(read(dir.path(), "src/generated/model.ts").contains("rules: []"));
}

#[test]
fn an_approves_relation_without_a_threshold_always_needs_approval() {
    let dir = tempfile::tempdir().unwrap();
    project(REFUND.split("Policy").next().unwrap(), dir.path()).unwrap();
    assert!(read(dir.path(), "src/generated/model.ts").contains(
        r#"{ policy: "Refund approval", limit: 0, inclusive: true, otherwise: "approval" }"#
    ));
}

#[test]
fn a_limit_without_an_approval_alternative_refuses_the_request() {
    let dir = tempfile::tempdir().unwrap();
    let source = format!(
        "{}Policy cap as:\n    forall f in flows: (f.quantity < 90)\n",
        REFUND.split("Relation").next().unwrap()
    );
    project(&source, dir.path()).unwrap();
    assert!(read(dir.path(), "src/generated/model.ts")
        .contains(r#"{ policy: "cap", limit: 90, inclusive: false, otherwise: "refuse" }"#));
}

#[test]
fn what_cannot_be_enforced_is_refused_and_nothing_is_written() {
    for condition in [
        "sum(f in flows: f.quantity) <= 50",
        "forall f in flows: (f.quantity > 5)",
        "forall f in flows: (f.quantity <= 50 or f.resource = \"Money\")",
        "forall f in flows: (f.quantity <= 50 or exists r in relations: (r.predicate = \"proposes\"))",
        "forall e in entities: (e.name != \"\")",
    ] {
        refused(
            &REFUND.replace(
                "forall f in flows: (f.quantity <= 50 or exists r in relations: (r.predicate = \"approves\"))",
                condition,
            ),
            "refund_over_50_needs_approval",
        );
    }
    // The policy asks for an approval the model gives nobody to grant.
    let start = REFUND.find("Relation").unwrap();
    let end = REFUND.find("Policy").unwrap();
    refused(
        &format!("{}{}", &REFUND[..start], &REFUND[end..]),
        "no 'approves' relation",
    );
    refused(&REFUND.replace("    via: flow \"Money\"\n", ""), "via");
    refused(
        &format!("{REFUND}Flow \"Money\" from \"Order\" to \"Customer\" quantity 5\n"),
        "more than one flow",
    );
    refused(&format!("{REFUND}Entity \"order\"\n"), "same capability");
}

/// The installed refund desk example supplies the pinned Cognate packages.
#[cfg(unix)]
fn cognate_modules() -> Option<std::path::PathBuf> {
    let dir = std::env::var_os("COGNATE_NODE_MODULES")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| {
                Path::new(&home).join("projects/cognate/examples/refund-desk/node_modules")
            })
        })?;
    dir.join("@godspeedai/cognate-runtime-bun")
        .exists()
        .then_some(dir)
}

#[cfg(unix)]
#[test]
fn the_generated_app_typechecks_and_enforces_the_approval() {
    let Some(modules) = cognate_modules() else {
        eprintln!("skipped: no installed Cognate packages (set COGNATE_NODE_MODULES)");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    project(REFUND, dir.path()).unwrap();
    std::os::unix::fs::symlink(&modules, dir.path().join("node_modules")).unwrap();
    std::fs::write(
        dir.path().join("src/app.test.ts"),
        include_str!("fixtures/domain_cognate_app.test.ts"),
    )
    .unwrap();
    for args in [
        &["node_modules/typescript/bin/tsc", "-p", "tsconfig.json"][..],
        &["test", "src/app.test.ts"][..],
    ] {
        let out = Command::new("bun")
            .args(args)
            .current_dir(dir.path())
            .output()
            .expect("bun starts");
        assert!(
            out.status.success(),
            "bun {args:?} failed:\n{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
}
