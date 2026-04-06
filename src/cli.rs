//! Command-line interface.

use std::path::PathBuf;
use std::process;

use clap::{Parser, ValueEnum};
use colored::Colorize;

use crate::envfile;
use crate::report::{self, Filter};
use crate::scanner;

/// kinkajou — find missing and dead env vars by cross-referencing your code
/// and your `.env` files.
#[derive(Parser, Debug)]
#[command(
    name = "kinkajou",
    version,
    about = "Find missing and dead env vars by cross-referencing your code and .env files",
    after_long_help = "EXAMPLES:
    kinkajou                       Scan the current directory
    kinkajou ./services/api        Scan a specific directory
    kinkajou --check               Exit 1 if issues found (CI-friendly)
    kinkajou --only missing        Only show missing vars
    kinkajou --only dead           Only show dead vars
    kinkajou --ignore 'tests/**'   Skip matching files (can be repeated)
    kinkajou -v                    Show file:line for every reference

EXIT CODES:
    0   No issues (or --check not set)
    1   Missing or dead vars found and --check was set
    2   Bad input — path does not exist or is not a directory"
)]
struct Cli {
    /// Project directory to scan (defaults to current directory).
    #[arg(default_value = ".", value_name = "PATH")]
    path: PathBuf,

    /// Exit with code 1 if any issues are found. Intended for CI.
    #[arg(long)]
    check: bool,

    /// Only report one category of issue.
    #[arg(long, value_enum, value_name = "KIND")]
    only: Option<OnlyKind>,

    /// Glob pattern to ignore (relative to PATH). Can be repeated.
    #[arg(long, value_name = "PATTERN")]
    ignore: Vec<String>,

    /// Show file:line for each env var reference.
    #[arg(short, long)]
    verbose: bool,
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum OnlyKind {
    Missing,
    Dead,
}

impl From<Option<OnlyKind>> for Filter {
    fn from(v: Option<OnlyKind>) -> Self {
        match v {
            Some(OnlyKind::Missing) => Filter::MissingOnly,
            Some(OnlyKind::Dead) => Filter::DeadOnly,
            None => Filter::All,
        }
    }
}

pub fn run() {
    let cli = Cli::parse();

    let path = match cli.path.canonicalize() {
        Ok(p) => p,
        Err(e) => {
            eprintln!(
                "{} cannot access '{}': {}",
                "error:".red().bold(),
                cli.path.display(),
                e
            );
            process::exit(2);
        }
    };

    if !path.is_dir() {
        eprintln!(
            "{} '{}' is not a directory",
            "error:".red().bold(),
            path.display()
        );
        process::exit(2);
    }

    let scan = scanner::scan(&path, &cli.ignore);
    let env = envfile::load(&path);

    if env.files_found.is_empty() {
        eprintln!(
            "{} no .env files found in {} (looked for: .env, .env.local, .env.example, …)",
            "warning:".yellow().bold(),
            path.display()
        );
    }

    if cli.verbose {
        for w in &scan.warnings {
            eprintln!("{} {}", "warning:".yellow(), w);
        }
    }

    let report = report::compute(&scan, &env);
    report::print(&report, &scan, &env, cli.only.into(), cli.verbose);

    if cli.check && report.has_issues() {
        process::exit(1);
    }
}
