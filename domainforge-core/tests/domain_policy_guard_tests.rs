//! Issue #210: a generated policy guard either enforces its policy or the
//! projection is refused. The behaviour tests run the generated code.
#![cfg(feature = "cli")]

use domainforge_core::parser::parse_to_graph;
use domainforge_core::projection::domain::{python, rust, typescript};
use domainforge_core::projection::sink::ArtifactSink;
use std::path::Path;
use std::process::Command;

fn model(policy: &str, extra: &str) -> String {
    format!(
        r#"@namespace "refunds"
Entity "Desk" in refunds
Entity "Customer" in refunds
Resource "Refund" USD in refunds
Flow "Refund" from "Desk" to "Customer" quantity 20
{extra}
Policy refund_over_50_needs_approval as:
    {policy}
"#
    )
}

const REFUND: &str =
    r#"forall f in flows: (f.quantity <= 50 or exists r in relations: (r.predicate = "approves"))"#;

const APPROVAL: &str = r#"Role "Agent" in refunds
Role "Lead" in refunds
Relation "Approval"
  subject: "Lead"
  predicate: "approves"
  object: "Agent""#;

type Emit = fn(
    &domainforge_core::graph::Graph,
    &str,
    Option<String>,
    &mut ArtifactSink,
) -> Result<Vec<String>, String>;

const EMITTERS: [(&str, Emit); 3] = [
    ("python", python::emit),
    ("typescript", typescript::emit),
    ("rust", rust::emit),
];

fn project(emit: Emit, source: &str, dir: &Path) -> Result<Vec<String>, String> {
    let graph = parse_to_graph(source).expect("model parses");
    emit(&graph, "model.sea", None, &mut ArtifactSink::Dir(dir))
}

#[track_caller]
fn run(command: &mut Command) {
    let out = command.output().expect("toolchain starts");
    assert!(
        out.status.success(),
        "{command:?} failed:\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

fn available(program: &str) -> bool {
    Command::new(program)
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

/// (amount, unit, approval relation in the model, accepted)
const CASES: [(&str, &str, bool, bool); 6] = [
    ("40", "USD", false, true),
    ("50", "USD", false, true),
    ("60", "USD", false, false),
    ("60", "USD", true, true),
    // A limit in USD says nothing about another unit: refuse.
    ("0.6", "kUSD", false, false),
    ("-inf", "USD", false, false),
];

fn source_for(approved: bool) -> String {
    model(REFUND, if approved { APPROVAL } else { "" })
}

#[test]
fn python_guard_enforces_the_policy() {
    let Some(python_bin) = ["python3", "python"].into_iter().find(|p| available(p)) else {
        panic!("python is required to run the generated code");
    };
    for (amount, unit, approved, accepted) in CASES {
        let dir = tempfile::tempdir().unwrap();
        project(python::emit, &source_for(approved), dir.path()).unwrap();
        let script = format!(
            r#"from refunds_domain.domain.aggregates import Refund
from refunds_domain.domain.errors import RefundOver50NeedsApprovalViolation
from refunds_domain.domain.roles import Role
from refunds_domain.domain.value_objects import Quantity
role = next(iter(Role), None)
try:
    Refund("r", "n").transfer_to_customer(Quantity(float("{amount}"), "{unit}"), role, "now")
    accepted = True
except RefundOver50NeedsApprovalViolation:
    accepted = False
assert accepted is {expected}, "{amount} {unit}"
"#,
            expected = if accepted { "True" } else { "False" }
        );
        run(Command::new(python_bin)
            .arg("-c")
            .arg(script)
            .env("PYTHONPATH", dir.path().join("src"))
            .current_dir(dir.path()));
    }
}

#[test]
fn rust_guard_enforces_the_policy() {
    for (amount, unit, approved, accepted) in CASES {
        let dir = tempfile::tempdir().unwrap();
        project(rust::emit, &source_for(approved), dir.path()).unwrap();
        let lib = dir.path().join("librefunds_domain.rlib");
        run(Command::new("rustc")
            .args([
                "--edition=2021",
                "--crate-type=lib",
                "--crate-name=refunds_domain",
            ])
            .arg(dir.path().join("src/lib.rs"))
            .arg("-o")
            .arg(&lib));
        let amount = if amount == "-inf" {
            "f64::NEG_INFINITY".to_string()
        } else {
            format!("{amount}_f64")
        };
        let main = format!(
            r#"use refunds_domain::{{aggregates::Refund, DomainError, Quantity}};
fn main() {{
    let refund = Refund {{ id: "r".into(), name: "n".into() }};
    let quantity = Quantity {{ amount: {amount}, unit: "{unit}".into() }};
    let result = refund.check_refund_over_50_needs_approval(&quantity);
    let expected = if {accepted} {{ Ok(()) }} else {{ Err(DomainError::RefundOver50NeedsApprovalViolation) }};
    assert_eq!(result, expected);
}}
"#
        );
        std::fs::write(dir.path().join("main.rs"), main).unwrap();
        let bin = dir.path().join("probe");
        run(Command::new("rustc")
            .arg("--edition=2021")
            .arg(dir.path().join("main.rs"))
            .arg("--extern")
            .arg(format!("refunds_domain={}", lib.display()))
            .arg("-o")
            .arg(&bin));
        run(&mut Command::new(&bin));
    }
}

#[test]
fn typescript_guard_enforces_the_policy() {
    if !available("bun") {
        eprintln!("SKIPPED: bun is not installed, generated TypeScript was not executed");
        return;
    }
    for (amount, unit, approved, accepted) in CASES {
        let dir = tempfile::tempdir().unwrap();
        project(typescript::emit, &source_for(approved), dir.path()).unwrap();
        let amount = if amount == "-inf" {
            "-Infinity"
        } else {
            amount
        };
        let script = format!(
            r#"import {{ Refund }} from "./domain/aggregates";
import {{ RefundOver50NeedsApprovalViolation }} from "./domain/errors";
let accepted = true;
try {{
  new Refund("r", "n").transferToCustomer({{ amount: {amount}, unit: "{unit}" }}, undefined as never, "now");
}} catch (e) {{
  if (!(e instanceof RefundOver50NeedsApprovalViolation)) throw e;
  accepted = false;
}}
if (accepted !== {accepted}) throw new Error("{amount} {unit}");
"#
        );
        let path = dir.path().join("src/probe.ts");
        std::fs::write(&path, script).unwrap();
        run(Command::new("bun").arg(&path));
    }
}

#[test]
fn a_policy_that_cannot_be_enforced_refuses_projection() {
    for policy in [
        // needs the history of all flows, which the aggregate does not hold
        "sum(f in flows: f.quantity) <= 100",
        // a property the generated command does not carry
        r#"forall f in flows: (f.channel = "web")"#,
        // runtime data, not fixed by the model
        r#"exists e in entities: (e.name = "Desk")"#,
        // negating a forall is not a per-operation rule
        "not (forall f in flows: (f.quantity > 50))",
        // unit conversion is not generated
        r#"forall f in flows: (f.quantity <= 50 "kg")"#,
    ] {
        for (language, emit) in EMITTERS {
            let dir = tempfile::tempdir().unwrap();
            let error = project(emit, &model(policy, ""), dir.path())
                .expect_err(&format!("{language} must refuse {policy}"));
            assert!(
                error.contains("refund_over_50_needs_approval") && error.contains("cannot enforce"),
                "{error}"
            );
            assert_eq!(
                std::fs::read_dir(dir.path()).unwrap().count(),
                0,
                "{language}"
            );
        }
    }
}

#[test]
fn a_permission_is_not_turned_into_a_refusal_of_operations() {
    let source = model(REFUND, "").replace(
        "refund_over_50_needs_approval as:",
        "refund_over_50_needs_approval per Constraint Permission priority 1 as:",
    );
    for (language, emit) in EMITTERS {
        let dir = tempfile::tempdir().unwrap();
        let error = project(emit, &source, dir.path()).expect_err(language);
        assert!(error.contains("cannot enforce"), "{error}");
    }
}

#[test]
fn a_prohibition_is_refused_and_never_turned_round() {
    let source = model(REFUND, "").replace(
        "refund_over_50_needs_approval as:",
        "refund_over_50_needs_approval per Constraint Prohibition priority 1 as:",
    );
    for (language, emit) in EMITTERS {
        let dir = tempfile::tempdir().unwrap();
        let error = project(emit, &source, dir.path()).expect_err(language);
        assert!(error.contains("cannot enforce"), "{error}");
    }
}

#[test]
fn no_generated_guard_body_is_empty() {
    // A statically true policy is the easiest one to emit as a no-op.
    for policy in [REFUND, "1 = 1"] {
        for (language, emit) in EMITTERS {
            let dir = tempfile::tempdir().unwrap();
            project(emit, &model(policy, ""), dir.path()).unwrap();
            let (file, raises) = match language {
                "python" => (
                    "src/refunds_domain/domain/aggregates.py",
                    "raise RefundOver50NeedsApprovalViolation()",
                ),
                "typescript" => (
                    "src/domain/aggregates.ts",
                    "throw new RefundOver50NeedsApprovalViolation();",
                ),
                _ => (
                    "src/aggregates.rs",
                    "return Err(DomainError::RefundOver50NeedsApprovalViolation);",
                ),
            };
            let body = std::fs::read_to_string(dir.path().join(file)).unwrap();
            assert_eq!(body.matches(raises).count(), 1, "{language}:\n{body}");
        }
    }
}
