//! Parse .env files.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// A single key/value definition parsed from a .env file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvDef {
    pub name: String,
    pub file: PathBuf,
    pub line: usize,
}

/// Default .env file names scanned in the project root.
pub const DEFAULT_ENV_FILES: &[&str] = &[
    ".env",
    ".env.local",
    ".env.example",
    ".env.sample",
    ".env.development",
    ".env.production",
    ".env.test",
];

/// Parsed .env files: map from var name → every place it is defined.
#[derive(Debug, Default, Clone)]
pub struct EnvFiles {
    pub defs: BTreeMap<String, Vec<EnvDef>>,
    pub files_found: Vec<PathBuf>,
}

impl EnvFiles {
    pub fn names(&self) -> impl Iterator<Item = &String> {
        self.defs.keys()
    }
}

/// Look for every default .env file under `root` (top level only) and parse
/// each one. Unknown files are ignored silently; parse errors on individual
/// lines are tolerated.
pub fn load<P: AsRef<Path>>(root: P) -> EnvFiles {
    let root = root.as_ref();
    let mut out = EnvFiles::default();
    for name in DEFAULT_ENV_FILES {
        let path = root.join(name);
        if !path.is_file() {
            continue;
        }
        let content = match fs::read_to_string(&path) {
            Ok(c) => c,
            Err(_) => continue,
        };
        out.files_found.push(path.clone());
        for (i, line) in content.lines().enumerate() {
            if let Some(name) = parse_line(line) {
                out.defs.entry(name.to_string()).or_default().push(EnvDef {
                    name: name.to_string(),
                    file: path.clone(),
                    line: i + 1,
                });
            }
        }
    }
    out
}

/// Parse a single .env line and return the variable name if it is a definition.
/// Supports `FOO=bar`, `export FOO=bar`, leading whitespace, and `#` comments.
fn parse_line(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return None;
    }
    let trimmed = trimmed
        .strip_prefix("export ")
        .unwrap_or(trimmed)
        .trim_start();
    let eq = trimmed.find('=')?;
    let name = trimmed[..eq].trim();
    if name.is_empty() {
        return None;
    }
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    if name.chars().next().is_none_or(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_simple() {
        assert_eq!(parse_line("FOO=bar"), Some("FOO"));
    }

    #[test]
    fn parse_export() {
        assert_eq!(parse_line("export DB_URL=postgres://"), Some("DB_URL"));
    }

    #[test]
    fn parse_with_whitespace() {
        assert_eq!(parse_line("   API_KEY = abc"), Some("API_KEY"));
    }

    #[test]
    fn parse_comment() {
        assert_eq!(parse_line("# FOO=bar"), None);
    }

    #[test]
    fn parse_blank() {
        assert_eq!(parse_line(""), None);
        assert_eq!(parse_line("   "), None);
    }

    #[test]
    fn parse_invalid_name() {
        assert_eq!(parse_line("1FOO=bar"), None);
        assert_eq!(parse_line("FOO-BAR=x"), None);
    }

    #[test]
    fn load_multiple_files() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(".env"), "FOO=1\nBAR=2\n").unwrap();
        fs::write(dir.path().join(".env.example"), "FOO=\nBAZ=\n").unwrap();
        let env = load(dir.path());
        let mut names: Vec<_> = env.names().cloned().collect();
        names.sort();
        assert_eq!(names, vec!["BAR", "BAZ", "FOO"]);
        assert_eq!(env.files_found.len(), 2);
    }
}
