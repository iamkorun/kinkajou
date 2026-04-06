//! Scan source files for env var references across multiple languages.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use globset::{Glob, GlobSet, GlobSetBuilder};
use once_cell::sync::Lazy;
use regex::Regex;
use walkdir::WalkDir;

/// A single reference to an environment variable found in source code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvRef {
    pub name: String,
    pub file: PathBuf,
    pub line: usize,
}

/// Default directory names that are skipped when walking a project.
const DEFAULT_IGNORED_DIRS: &[&str] = &[
    "target",
    "node_modules",
    ".git",
    "dist",
    "build",
    "__pycache__",
    ".venv",
    "venv",
    ".next",
    ".nuxt",
];

/// Language the scanner recognises. Each variant knows its file extensions
/// and the regexes used to find env var references.
#[derive(Debug, Clone, Copy)]
enum Language {
    Rust,
    Python,
    JavaScript,
    Go,
    Shell,
}

impl Language {
    fn from_path(path: &Path) -> Option<Self> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        match ext.as_str() {
            "rs" => Some(Self::Rust),
            "py" => Some(Self::Python),
            "js" | "jsx" | "ts" | "tsx" | "mjs" | "cjs" => Some(Self::JavaScript),
            "go" => Some(Self::Go),
            "sh" | "bash" | "zsh" => Some(Self::Shell),
            _ => None,
        }
    }

    fn patterns(&self) -> &'static [Regex] {
        match self {
            Self::Rust => RUST_PATTERNS.as_slice(),
            Self::Python => PYTHON_PATTERNS.as_slice(),
            Self::JavaScript => JS_PATTERNS.as_slice(),
            Self::Go => GO_PATTERNS.as_slice(),
            Self::Shell => SHELL_PATTERNS.as_slice(),
        }
    }
}

fn rx(pat: &str) -> Regex {
    Regex::new(pat).expect("invalid regex")
}

static RUST_PATTERNS: Lazy<Vec<Regex>> = Lazy::new(|| {
    vec![
        rx(r#"(?:std::)?env::var(?:_os)?\s*\(\s*"([A-Za-z_][A-Za-z0-9_]*)""#),
        rx(r#"(?:std::)?env!\s*\(\s*"([A-Za-z_][A-Za-z0-9_]*)""#),
        rx(r#"option_env!\s*\(\s*"([A-Za-z_][A-Za-z0-9_]*)""#),
    ]
});

static PYTHON_PATTERNS: Lazy<Vec<Regex>> = Lazy::new(|| {
    vec![
        rx(r#"os\.environ\s*\[\s*["']([A-Za-z_][A-Za-z0-9_]*)["']\s*\]"#),
        rx(r#"os\.environ\.get\s*\(\s*["']([A-Za-z_][A-Za-z0-9_]*)["']"#),
        rx(r#"os\.getenv\s*\(\s*["']([A-Za-z_][A-Za-z0-9_]*)["']"#),
    ]
});

static JS_PATTERNS: Lazy<Vec<Regex>> = Lazy::new(|| {
    vec![
        rx(r#"process\.env\.([A-Za-z_][A-Za-z0-9_]*)"#),
        rx(r#"process\.env\s*\[\s*["']([A-Za-z_][A-Za-z0-9_]*)["']\s*\]"#),
        rx(r#"import\.meta\.env\.([A-Za-z_][A-Za-z0-9_]*)"#),
    ]
});

static GO_PATTERNS: Lazy<Vec<Regex>> = Lazy::new(|| {
    vec![
        rx(r#"os\.Getenv\s*\(\s*"([A-Za-z_][A-Za-z0-9_]*)""#),
        rx(r#"os\.LookupEnv\s*\(\s*"([A-Za-z_][A-Za-z0-9_]*)""#),
    ]
});

static SHELL_PATTERNS: Lazy<Vec<Regex>> = Lazy::new(|| {
    vec![
        rx(r#"\$\{([A-Za-z_][A-Za-z0-9_]*)"#),
        rx(r#"\$([A-Za-z_][A-Za-z0-9_]*)"#),
    ]
});

/// Result of scanning a project directory: a map from env var name to every
/// reference found for that name.
#[derive(Debug, Default, Clone)]
pub struct ScanResult {
    pub refs: BTreeMap<String, Vec<EnvRef>>,
    pub files_scanned: usize,
    pub warnings: Vec<String>,
}

impl ScanResult {
    pub fn names(&self) -> impl Iterator<Item = &String> {
        self.refs.keys()
    }
}

/// Scan `root` for environment variable references. `extra_ignores` is a list
/// of user-supplied glob patterns to skip (matched against paths relative to
/// `root`).
pub fn scan<P: AsRef<Path>>(root: P, extra_ignores: &[String]) -> ScanResult {
    let root = root.as_ref();
    let ignore_set = build_ignore_set(extra_ignores);
    let mut result = ScanResult::default();

    let walker = WalkDir::new(root).follow_links(false).into_iter();
    for entry in walker.filter_entry(|e| !is_default_ignored_dir(e.path())) {
        let entry = match entry {
            Ok(e) => e,
            Err(err) => {
                result.warnings.push(format!("walk error: {err}"));
                continue;
            }
        };

        if !entry.file_type().is_file() {
            continue;
        }

        let path = entry.path();
        let rel = path.strip_prefix(root).unwrap_or(path);
        if ignore_set.is_match(rel) {
            continue;
        }

        let Some(lang) = Language::from_path(path) else {
            continue;
        };

        let content = match fs::read_to_string(path) {
            Ok(c) => c,
            Err(e) => {
                // Skip binary / unreadable files with a warning rather than crashing.
                result
                    .warnings
                    .push(format!("skipped {}: {}", path.display(), e));
                continue;
            }
        };

        result.files_scanned += 1;
        scan_text(&content, lang, path, &mut result.refs);
    }

    result
}

fn is_default_ignored_dir(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .map(|n| DEFAULT_IGNORED_DIRS.contains(&n))
        .unwrap_or(false)
}

fn build_ignore_set(patterns: &[String]) -> GlobSet {
    let mut builder = GlobSetBuilder::new();
    for p in patterns {
        if let Ok(g) = Glob::new(p) {
            builder.add(g);
        }
    }
    builder.build().unwrap_or_else(|_| GlobSet::empty())
}

fn scan_text(
    content: &str,
    lang: Language,
    path: &Path,
    out: &mut BTreeMap<String, Vec<EnvRef>>,
) {
    for (lineno, line) in content.lines().enumerate() {
        // Quick skip for comments in shell so we do not match $FOO in comments?
        // We intentionally keep comments — devs reference env in comments too and
        // false positives in comments are better than silent misses for shell.
        for rx in lang.patterns() {
            for caps in rx.captures_iter(line) {
                if let Some(m) = caps.get(1) {
                    let name = m.as_str().to_string();
                    if is_shell_noise(lang, &name) {
                        continue;
                    }
                    out.entry(name.clone()).or_default().push(EnvRef {
                        name,
                        file: path.to_path_buf(),
                        line: lineno + 1,
                    });
                }
            }
        }
    }
}

/// Filter out common shell positional params and builtins that look like vars.
fn is_shell_noise(lang: Language, name: &str) -> bool {
    if !matches!(lang, Language::Shell) {
        return false;
    }
    matches!(
        name,
        "PWD" | "OLDPWD" | "IFS" | "PS1" | "PS2" | "PS3" | "PS4" | "RANDOM" | "SECONDS"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan_snippet(src: &str, lang: Language) -> Vec<String> {
        let mut out = BTreeMap::new();
        scan_text(src, lang, Path::new("x"), &mut out);
        out.into_keys().collect()
    }

    #[test]
    fn rust_patterns() {
        let src = r#"
            let a = env::var("FOO").unwrap();
            let b = std::env::var("BAR").ok();
            let c = env!("BAZ");
            let d = option_env!("QUX");
        "#;
        let mut names = scan_snippet(src, Language::Rust);
        names.sort();
        assert_eq!(names, vec!["BAR", "BAZ", "FOO", "QUX"]);
    }

    #[test]
    fn python_patterns() {
        let src = r#"
import os
a = os.environ["DB_URL"]
b = os.environ.get('API_KEY')
c = os.getenv("PORT")
        "#;
        let mut names = scan_snippet(src, Language::Python);
        names.sort();
        assert_eq!(names, vec!["API_KEY", "DB_URL", "PORT"]);
    }

    #[test]
    fn js_patterns() {
        let src = r#"
const a = process.env.NODE_ENV;
const b = process.env["STRIPE_KEY"];
const c = import.meta.env.VITE_URL;
        "#;
        let mut names = scan_snippet(src, Language::JavaScript);
        names.sort();
        assert_eq!(names, vec!["NODE_ENV", "STRIPE_KEY", "VITE_URL"]);
    }

    #[test]
    fn go_patterns() {
        let src = r#"
v := os.Getenv("FOO")
w, ok := os.LookupEnv("BAR")
        "#;
        let mut names = scan_snippet(src, Language::Go);
        names.sort();
        assert_eq!(names, vec!["BAR", "FOO"]);
    }

    #[test]
    fn shell_patterns() {
        let src = r#"
echo $HOME
echo "${DATABASE_URL}"
        "#;
        let names = scan_snippet(src, Language::Shell);
        assert!(names.contains(&"HOME".to_string()));
        assert!(names.contains(&"DATABASE_URL".to_string()));
    }

    #[test]
    fn language_from_path() {
        assert!(matches!(
            Language::from_path(Path::new("src/lib.rs")),
            Some(Language::Rust)
        ));
        assert!(matches!(
            Language::from_path(Path::new("app.ts")),
            Some(Language::JavaScript)
        ));
        assert!(Language::from_path(Path::new("README.md")).is_none());
    }
}
