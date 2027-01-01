//! `domain-cognate`: a Cognate application that enforces the model's policies, or no output.

use domainforge_core::parser::{parse_to_graph, parse_to_graph_with_options, ParseOptions};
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

const OPERATIONS: &str = include_str!("fixtures/domain_cognate_operations.sea");
const REFUND_DESK: &str = include_str!("fixtures/domain_cognate_refund_desk.sea");

#[test]
fn operations_records_and_enums_come_from_the_contract() {
    let dir = tempfile::tempdir().unwrap();
    project(OPERATIONS, dir.path()).unwrap();
    let model = read(dir.path(), "src/generated/model.ts");
    for expected in [
        r#""operation.issue_refund""#,
        r#"export type Reason = "damaged" | "late";"#,
        "export interface IssueRefundInput {",
        "export interface RefundEntity {",
        r#"readonly "refund_id": string;"#,
        r#"readonly "amount": string;"#,
        r#"readonly "reason": Reason;"#,
        "refund_over_limit",
        r#"semanticId: "shop::Refund""#,
    ] {
        assert!(model.contains(expected), "{expected}\n{model}");
    }
    assert!(read(dir.path(), "src/host.ts").contains("operation.issue_refund is not implemented"));
}

#[test]
fn a_record_may_not_shadow_a_type_the_generated_code_uses() {
    refused(
        &format!("{OPERATIONS}record Readonly {{\n    value: string\n}}\n"),
        "Readonly",
    );
}

#[test]
fn every_declared_field_is_an_own_property_of_its_shape() {
    let dir = tempfile::tempdir().unwrap();
    project(
        &format!("{OPERATIONS}record Odd {{\n    __proto__: string\n}}\n"),
        dir.path(),
    )
    .unwrap();
    project(
        &OPERATIONS.replace(
            "    reason: Reason\n",
            "    reason: Reason\n    __proto__: string\n",
        ),
        dir.path(),
    )
    .unwrap();
    assert!(read(dir.path(), "src/generated/model.ts").contains(r#"["__proto__"]: {"#));
}

#[test]
fn a_namespace_the_model_file_does_not_state_is_refused() {
    let source = REFUND.replace("@namespace \"refunds\"\n", "");
    let options = ParseOptions {
        default_namespace: Some("registry".to_string()),
        ..Default::default()
    };
    let graph = parse_to_graph_with_options(&source, &options).expect("model parses");
    let dir = tempfile::tempdir().unwrap();
    let error = cognate::emit(&graph, &source, &mut ArtifactSink::Dir(dir.path()))
        .expect_err("projection must refuse");
    assert!(error.contains("@namespace"), "{error}");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn a_prohibition_is_not_compiled_as_its_opposite() {
    let source = REFUND.replace(
        "needs_approval as:",
        "needs_approval per Constraint Prohibition priority 1 as:",
    );
    assert_ne!(source, REFUND);
    refused(&source, "Prohibition");
}

#[test]
fn a_limit_the_parser_would_round_is_refused() {
    for limit in [
        "50.0000000000000001",
        "9007199254740993",
        "0.09999999999999999999999999999",
    ] {
        refused(
            &REFUND.replace("<= 50", &format!("<= {limit}")),
            "cannot be held exactly",
        );
        refused(
            &OPERATIONS.replace("<= 50.00", &format!("<= {limit}")),
            "cannot be held exactly",
        );
    }
}

#[test]
fn an_operation_the_app_cannot_enforce_is_refused() {
    for (from, to, expected) in [
        ("direction inbound", "direction internal", "direction"),
        (
            "amount: decimal (exclusive_min 0)\n    reason: Reason\n    issued_at: timestamp\n}\n\nrecord",
            "amount: decimal (exclusive_min 0)\n    reason: Reason default \"late\"\n    issued_at: timestamp\n}\n\nrecord",
            "default",
        ),
        ("amount <= 50.00", "state.amount <= 50", "refund_limit"),
        ("@namespace \"shop\"\n", "", "@namespace"),
    ] {
        assert!(OPERATIONS.contains(from), "{from}");
        refused(&OPERATIONS.replacen(from, to, 1), expected);
    }
    // A policy no operation binds must still be enforceable.
    refused(
        &format!("{OPERATIONS}policy loose per Constraint Obligation priority 1 as: amount <= 1\n"),
        "loose",
    );
}

/// Install the generated app's pinned packages, typecheck it, and run `suite` inside it.
/// The callers are `#[ignore]`d, so a run without them is not reported as passed.
#[cfg(unix)]
fn run_generated_app(source: &str, suite: &str) {
    let dir = tempfile::tempdir().unwrap();
    project(source, dir.path()).unwrap();
    let bun = |args: &[&str]| {
        Command::new("bun")
            .args(args)
            .current_dir(dir.path())
            .output()
            .expect("bun starts")
    };
    // An installed tree can be supplied for offline runs; CI always installs.
    match std::env::var_os("COGNATE_NODE_MODULES") {
        Some(modules) if std::env::var_os("CI").is_none() => {
            std::os::unix::fs::symlink(modules, dir.path().join("node_modules")).unwrap();
        }
        _ => {
            let out = bun(&["install"]);
            assert!(
                out.status.success(),
                "bun install failed:\n{}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
    }
    std::fs::write(dir.path().join("src/app.test.ts"), suite).unwrap();
    for args in [
        &["node_modules/typescript/bin/tsc", "-p", "tsconfig.json"][..],
        &["test", "src/app.test.ts"][..],
    ] {
        let out = bun(args);
        assert!(
            out.status.success(),
            "bun {args:?} failed:\n{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

#[cfg(unix)]
#[test]
#[ignore = "requires bun and the npm registry"]
fn the_refund_desk_app_installs_typechecks_and_enforces_the_approval() {
    run_generated_app(
        REFUND_DESK,
        include_str!("fixtures/domain_cognate_app.test.ts"),
    );
}

#[cfg(unix)]
#[test]
#[ignore = "requires bun and the npm registry"]
fn the_operations_app_installs_typechecks_and_enforces_the_contract() {
    run_generated_app(
        OPERATIONS,
        include_str!("fixtures/domain_cognate_operations.test.ts"),
    );
}
