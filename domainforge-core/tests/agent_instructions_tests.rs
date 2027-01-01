//! `.agents/lessons/omc_stalling_fix.md`: an installed agent toolkit once wrote "never do it yourself,
//! delegate" and "never finish without approval" into this repository's instructions, and agents then
//! never finished a report. Such a rule must come with the exception for written deliverables.
use std::path::{Path, PathBuf};

const EXCEPTION: &str = "exception: direct writing tasks";

/// Why these instructions would stall a writing task, if they would.
fn stalls(text: &str) -> Option<&'static str> {
    // Emphasis and line breaks do not change what a rule says.
    let words = text
        .to_lowercase()
        .replace(['*', '_', '`', '#', '>'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if words.contains(EXCEPTION) {
        return None;
    }
    for sentence in words.split(['.', '!', ';']) {
        let forbids = sentence.contains("never ") || sentence.contains("must not ");
        if forbids && sentence.contains("delegate to") {
            return Some("forbids direct work and delegates it");
        }
        if forbids && sentence.contains("without") && sentence.contains("architect") {
            return Some("forbids finishing without an architect");
        }
    }
    None
}

/// Every file an agent reads as standing instructions in this repository.
fn instruction_files() -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "md" || e == "mdc") {
                out.push(path);
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files: Vec<PathBuf> = [
        "AGENTS.md",
        "CLAUDE.md",
        "GEMINI.md",
        ".agents/AGENTS.md",
        ".agents/CLAUDE.md",
        ".claude/CLAUDE.md",
        ".github/copilot-instructions.md",
    ]
    .iter()
    .map(|f| root.join(f))
    .filter(|f| f.is_file())
    .collect();
    for dir in [
        ".claude/rules",
        ".claude/skills",
        ".claude/agents",
        ".cursor/rules",
    ] {
        walk(&root.join(dir), &mut files);
    }
    files
}

#[test]
fn no_instruction_file_makes_an_agent_delegate_forever() {
    let files = instruction_files();
    assert!(
        files.iter().any(|f| f.ends_with(".agents/AGENTS.md")),
        "the repository's own instructions were not found"
    );
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(stalls(&text), None, "{}", file.display());
    }
}

#[test]
fn the_rules_that_caused_the_stall_are_caught_unless_excepted() {
    for rule in [
        "1. **NEVER do code changes directly** — delegate to executor/writer",
        "Never claim completion without\nArchitect approval.",
    ] {
        assert!(stalls(rule).is_some(), "{rule}");
        let excepted =
            format!("{rule}\n### Exception: Direct Writing Tasks\nWrite reports directly.");
        assert_eq!(stalls(&excepted), None);
    }
    assert_eq!(stalls("You may delegate to another agent."), None);
}
