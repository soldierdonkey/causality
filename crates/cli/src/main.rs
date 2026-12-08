//! The `cg` command. See `docs/features/cli.md`.

mod bundle;
mod check;
mod load;
mod stress;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};

#[derive(Parser)]
#[command(name = "cg", version, about = "Causal history graph: check, bundle and lay out graphs")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Check graph folders for errors and warnings
    Check {
        /// Graph folders, for example content/assignment
        #[arg(required = true)]
        graphs: Vec<PathBuf>,
        /// Output style: plain text, or GitHub Actions annotations
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Bundle every graph under a content folder into JSON for the app
    Bundle {
        /// The content folder
        content: PathBuf,
        /// Where to write the bundle, for example crates/app/graphs
        #[arg(long)]
        out: PathBuf,
        /// Also bundle test graphs (folders starting with `_`), marked hidden
        #[arg(long)]
        include_tests: bool,
    },
    /// Apply a downloaded layout.json to a graph's node files
    ApplyLayout {
        /// The layout.json from a layout download
        layout: PathBuf,
        /// The graph folder to update
        graph: PathBuf,
    },
    /// Generate the deterministic stress-test graph
    Stress {
        /// Number of nodes
        #[arg(long, default_value_t = 200)]
        nodes: usize,
        /// Share of nodes that are minor, from 0 to 1
        #[arg(long, default_value_t = 0.8)]
        minor_ratio: f64,
        /// Random seed
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// Output graph folder, for example content/_stress
        #[arg(long)]
        out: PathBuf,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Text,
    Github,
}

fn main() -> ExitCode {
    let name = match Cli::parse().command {
        Command::Check { graphs, format } => return check::run(&graphs, format),
        Command::Bundle { content, out, include_tests } => return bundle::run(&content, &out, include_tests),
        Command::ApplyLayout { .. } => "apply-layout",
        Command::Stress { nodes, minor_ratio, seed, out } => {
            return stress::run(&stress::Params { nodes, minor_ratio, seed }, &out);
        }
    };
    eprintln!("cg {name}: not yet implemented");
    ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn arguments_are_well_formed() {
        Cli::command().debug_assert();
    }
}
