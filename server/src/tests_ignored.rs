//! The CI integration job runs `cargo test -- --ignored --skip soak` against a
//! Postgres service. That command is right only while every ignored test either
//! needs Postgres or lives under a module path with "soak" in it.

use std::path::{Path, PathBuf};
use std::{env, fs, process};

const SOURCE_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
const IGNORE_PREFIX: &str = "#[ignore";
const POSTGRES_REASON: &str = "#[ignore = \"needs Postgres at MTG_TEST_DATABASE_URL\"]";
const SOAK_PATH_MARKER: &str = "soak";

fn rust_files(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("read the source directory") {
        let path = entry.expect("read a directory entry").path();
        if path.is_dir() {
            rust_files(&path, files);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            files.push(path);
        }
    }
}

/// One `file:line` for each ignored test the CI command would get wrong.
fn misplaced_ignores(source_dir: &Path) -> Vec<String> {
    let mut files = Vec::new();
    rust_files(source_dir, &mut files);
    let mut misplaced = Vec::new();
    for path in files {
        let relative = path.strip_prefix(source_dir).expect("under the source dir");
        let in_soak_path = relative.to_string_lossy().contains(SOAK_PATH_MARKER);
        let text = fs::read_to_string(&path).expect("read a source file");
        for (index, line) in text.lines().enumerate() {
            let line = line.trim();
            if !line.starts_with(IGNORE_PREFIX) {
                continue;
            }
            let needs_postgres = line == POSTGRES_REASON;
            if needs_postgres == in_soak_path {
                misplaced.push(format!("{}:{}", relative.display(), index + 1));
            }
        }
    }
    misplaced
}

#[test]
fn every_ignored_test_needs_postgres_or_is_a_soak() {
    assert_eq!(
        misplaced_ignores(Path::new(SOURCE_DIR)),
        Vec::<String>::new()
    );
}

#[test]
fn an_ignored_test_outside_the_soaks_without_postgres_is_reported() {
    let dir = env::temp_dir().join(format!("mtg-ignored-{}", process::id()));
    fs::create_dir_all(dir.join("store")).expect("create the fixture dir");
    fs::write(
        dir.join("store/tests_slow.rs"),
        "#[test]\n#[ignore = \"slow\"]\nfn slow() {}\n",
    )
    .expect("write the fixture");
    let misplaced = misplaced_ignores(&dir);
    fs::remove_dir_all(&dir).expect("remove the fixture dir");
    assert_eq!(misplaced, vec!["store/tests_slow.rs:2".to_string()]);
}
