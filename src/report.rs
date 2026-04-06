//! Cross-reference scan results and .env files to compute the diff.

use std::collections::BTreeSet;

use colored::Colorize;

use crate::envfile::EnvFiles;
use crate::scanner::ScanResult;

/// What the report should include.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    All,
    MissingOnly,
    DeadOnly,
}

/// Computed diff between env references in code and definitions in .env files.
#[derive(Debug, Default, Clone)]
pub struct Report {
    /// Referenced in code but not defined in ANY .env file.
    pub missing: Vec<String>,
    /// Defined in .env files but never referenced in code.
    pub dead: Vec<String>,
}

impl Report {
    pub fn has_issues(&self) -> bool {
        !self.missing.is_empty() || !self.dead.is_empty()
    }
}

/// Compare `scan` against `env` and produce a report.
pub fn compute(scan: &ScanResult, env: &EnvFiles) -> Report {
    let code_names: BTreeSet<&String> = scan.refs.keys().collect();
    let env_names: BTreeSet<&String> = env.defs.keys().collect();

    let missing: Vec<String> = code_names
        .difference(&env_names)
        .map(|s| (*s).clone())
        .collect();
    let dead: Vec<String> = env_names
        .difference(&code_names)
        .map(|s| (*s).clone())
        .collect();

    Report { missing, dead }
}

/// Render the report to stdout. If `verbose` is true, each reference is
/// annotated with the file and line where it was found.
pub fn print(
    report: &Report,
    scan: &ScanResult,
    env: &EnvFiles,
    filter: Filter,
    verbose: bool,
) {
    let show_missing = matches!(filter, Filter::All | Filter::MissingOnly);
    let show_dead = matches!(filter, Filter::All | Filter::DeadOnly);

    if !report.has_issues() {
        println!(
            "{} {} env vars in sync across {} code file(s) and {} .env file(s)",
            "✓".green().bold(),
            "kinkajou:".bold(),
            scan.files_scanned,
            env.files_found.len()
        );
        return;
    }

    if show_missing && !report.missing.is_empty() {
        println!(
            "{} {} var(s) referenced in code but missing from .env files:",
            "✗".red().bold(),
            report.missing.len()
        );
        for name in &report.missing {
            println!("  {} {}", "-".red(), name.bold());
            if verbose {
                if let Some(refs) = scan.refs.get(name) {
                    for r in refs {
                        println!(
                            "      {} {}:{}",
                            "at".dimmed(),
                            r.file.display(),
                            r.line
                        );
                    }
                }
            }
        }
    }

    if show_missing && show_dead && !report.missing.is_empty() && !report.dead.is_empty() {
        println!();
    }

    if show_dead && !report.dead.is_empty() {
        println!(
            "{} {} var(s) defined in .env but never used in code:",
            "!".yellow().bold(),
            report.dead.len()
        );
        for name in &report.dead {
            println!("  {} {}", "-".yellow(), name.bold());
            if verbose {
                if let Some(defs) = env.defs.get(name) {
                    for d in defs {
                        println!(
                            "      {} {}:{}",
                            "at".dimmed(),
                            d.file.display(),
                            d.line
                        );
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::envfile::EnvDef;
    use crate::scanner::EnvRef;
    use std::path::PathBuf;

    fn scan_with(names: &[&str]) -> ScanResult {
        let mut s = ScanResult::default();
        for n in names {
            s.refs.insert(
                (*n).into(),
                vec![EnvRef {
                    name: (*n).into(),
                    file: PathBuf::from("x.rs"),
                    line: 1,
                }],
            );
        }
        s
    }

    fn env_with(names: &[&str]) -> EnvFiles {
        let mut e = EnvFiles::default();
        for n in names {
            e.defs.insert(
                (*n).into(),
                vec![EnvDef {
                    name: (*n).into(),
                    file: PathBuf::from(".env"),
                    line: 1,
                }],
            );
        }
        e
    }

    #[test]
    fn all_in_sync() {
        let s = scan_with(&["FOO", "BAR"]);
        let e = env_with(&["FOO", "BAR"]);
        let r = compute(&s, &e);
        assert!(!r.has_issues());
    }

    #[test]
    fn detects_missing() {
        let s = scan_with(&["FOO", "BAR"]);
        let e = env_with(&["FOO"]);
        let r = compute(&s, &e);
        assert_eq!(r.missing, vec!["BAR"]);
        assert!(r.dead.is_empty());
    }

    #[test]
    fn detects_dead() {
        let s = scan_with(&["FOO"]);
        let e = env_with(&["FOO", "STALE"]);
        let r = compute(&s, &e);
        assert!(r.missing.is_empty());
        assert_eq!(r.dead, vec!["STALE"]);
    }

    #[test]
    fn detects_both() {
        let s = scan_with(&["A", "B"]);
        let e = env_with(&["B", "C"]);
        let r = compute(&s, &e);
        assert_eq!(r.missing, vec!["A"]);
        assert_eq!(r.dead, vec!["C"]);
        assert!(r.has_issues());
    }
}
