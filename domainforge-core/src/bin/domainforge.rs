use clap::Parser;
use domainforge_core::cli::{
    authority, contract, envelope, evaluate, feasibility, format, import, normalize, pack, parse,
    project, registry, test, validate, validate_kg, Cli, Commands,
};

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    // TODO: Setup logging/tracing based on cli.verbose/quiet

    match cli.command {
        Commands::Parse(args) => parse::run(args),
        Commands::Validate(args) => validate::run(args),
        Commands::Import(args) => import::run(args),
        Commands::Project(args) => project::run(args),
        Commands::Format(args) => format::run(args),
        Commands::Test(args) => test::run(args),
        Commands::ValidateKg(args) => validate_kg::run(args),
        Commands::Normalize(args) => normalize::run(args),
        Commands::Registry(args) => registry::run(args),
        Commands::Authority(args) => authority::run(args),
        Commands::Pack(args) => pack::run(args),
        Commands::Contract(args) => contract::run(args),
        Commands::Envelope(args) => envelope::run(args),
        Commands::Evaluate(args) => evaluate::run(args),
        Commands::Feasibility(args) => feasibility::run(args),
    }
}
