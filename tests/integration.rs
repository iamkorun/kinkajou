use std::fs;

use assert_cmd::Command;
use predicates::prelude::*;
use predicates::str::contains;
use tempfile::tempdir;

fn setup_project() -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("src")).unwrap();

    // Rust file referencing FOO (missing) and DB_URL (defined).
    fs::write(
        root.join("src/main.rs"),
        r#"
fn main() {
    let _ = std::env::var("DB_URL").unwrap();
    let _ = env::var("FOO").ok();
}
"#,
    )
    .unwrap();

    // .env file defining DB_URL (used) and STALE_KEY (dead).
    fs::write(root.join(".env"), "DB_URL=postgres://x\nSTALE_KEY=unused\n").unwrap();

    dir
}

#[test]
fn reports_missing_and_dead() {
    let dir = setup_project();
    Command::cargo_bin("kinkajou")
        .unwrap()
        .arg(dir.path())
        .assert()
        .success()
        .stdout(contains("FOO"))
        .stdout(contains("STALE_KEY"));
}

#[test]
fn check_flag_exits_nonzero_on_issues() {
    let dir = setup_project();
    Command::cargo_bin("kinkajou")
        .unwrap()
        .arg(dir.path())
        .arg("--check")
        .assert()
        .failure()
        .code(1);
}

#[test]
fn clean_project_is_in_sync() {
    let dir = tempdir().unwrap();
    fs::create_dir_all(dir.path().join("src")).unwrap();
    fs::write(
        dir.path().join("src/main.rs"),
        r#"fn main() { let _ = std::env::var("DB_URL"); }"#,
    )
    .unwrap();
    fs::write(dir.path().join(".env"), "DB_URL=x\n").unwrap();

    Command::cargo_bin("kinkajou")
        .unwrap()
        .arg(dir.path())
        .arg("--check")
        .assert()
        .success()
        .stdout(contains("in sync"));
}

#[test]
fn only_missing_filter_hides_dead() {
    let dir = setup_project();
    Command::cargo_bin("kinkajou")
        .unwrap()
        .args([dir.path().to_str().unwrap(), "--only", "missing"])
        .assert()
        .success()
        .stdout(contains("FOO"))
        .stdout(contains("STALE_KEY").not());
}

#[test]
fn only_dead_filter_hides_missing() {
    let dir = setup_project();
    Command::cargo_bin("kinkajou")
        .unwrap()
        .args([dir.path().to_str().unwrap(), "--only", "dead"])
        .assert()
        .success()
        .stdout(contains("STALE_KEY"))
        .stdout(contains("FOO").not());
}

#[test]
fn ignore_flag_skips_files() {
    let dir = setup_project();
    // Add another file that references BAZ; ignoring it should make BAZ
    // disappear from the missing list.
    fs::write(
        dir.path().join("src/ignored.rs"),
        r#"fn x() { let _ = env::var("BAZ"); }"#,
    )
    .unwrap();
    Command::cargo_bin("kinkajou")
        .unwrap()
        .args([
            dir.path().to_str().unwrap(),
            "--ignore",
            "src/ignored.rs",
        ])
        .assert()
        .success()
        .stdout(contains("BAZ").not());
}

#[test]
fn verbose_shows_file_line() {
    let dir = setup_project();
    Command::cargo_bin("kinkajou")
        .unwrap()
        .args([dir.path().to_str().unwrap(), "--verbose"])
        .assert()
        .success()
        .stdout(contains("main.rs"));
}

#[test]
fn bad_path_exits_2() {
    Command::cargo_bin("kinkajou")
        .unwrap()
        .arg("/nonexistent/path/for/kinkajou/test")
        .assert()
        .failure()
        .code(2);
}
