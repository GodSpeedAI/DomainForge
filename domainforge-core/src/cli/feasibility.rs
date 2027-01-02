use crate::feasibility::question::answer;
use crate::projection::institution::{project_institution_in_memory, INSTITUTION_FILE};
use crate::registry::NamespaceRegistry;
use anyhow::{anyhow, Context, Result};
use clap::Parser;
use serde_json::{json, Value};
use std::fs::read_to_string;
use std::path::{Path, PathBuf};
use std::process::exit;

/// Decide whether the work of an organization can be given out so that nobody checks or settles what they worked on.
///
/// Without --asked the people the model names are used. With it the answer is for who holds each role now and for what has
/// happened in a case already. docs/reference/feasibility.md describes both documents.
///
/// Exit status: 0 whenever there is an answer, whatever it is; 2 when the question cannot be read; 3 with --require when the
/// answer is not `holds`.
#[derive(Parser)]
pub struct FeasibilityArgs {
    /// A .sea model, or the institution.json projected from one
    pub target: PathBuf,

    /// JSON with `holders` and `case`; `-` reads it from standard input
    #[arg(long)]
    pub asked: Option<PathBuf>,

    /// World name the `world_ref` is minted under (.sea only; the default is the namespace)
    #[arg(long = "world-name")]
    pub world_name: Option<String>,

    /// Fail unless the answer is `holds`
    #[arg(long)]
    pub require: bool,
}

fn json_file(path: &Path) -> Result<Value> {
    let text = if path == Path::new("-") {
        std::io::read_to_string(std::io::stdin())?
    } else {
        read_to_string(path).with_context(|| format!("Failed to read {}", path.display()))?
    };
    serde_json::from_str(&text).with_context(|| format!("{} is no JSON", path.display()))
}

fn decide(args: &FeasibilityArgs) -> Result<Value> {
    let institution = if args.target.extension().is_some_and(|e| e == "sea") {
        let source = read_to_string(&args.target)
            .with_context(|| format!("Failed to read {}", args.target.display()))?;
        let registry = NamespaceRegistry::discover(&args.target)?;
        let (graph, world) = super::project::institution_world(
            &args.target,
            &source,
            registry.as_ref(),
            args.world_name.as_deref(),
        )?;
        let files =
            project_institution_in_memory(&graph, &world.to_string()).map_err(|e| anyhow!(e))?;
        serde_json::from_str(&files[INSTITUTION_FILE])?
    } else {
        json_file(&args.target)?
    };
    let asked = match &args.asked {
        Some(path) => json_file(path)?,
        None => json!({}),
    };
    answer(&institution, &asked).map_err(|e| anyhow!(e))
}

pub fn run(args: FeasibilityArgs) -> Result<()> {
    let answer = decide(&args).unwrap_or_else(|e| {
        eprintln!("error: {e:#}");
        exit(2);
    });
    println!("{}", serde_json::to_string_pretty(&answer)?);
    if args.require && answer["verdict"] != "holds" {
        exit(3);
    }
    Ok(())
}
