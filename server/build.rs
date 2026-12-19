//! Sets `MTG_BUILD_ID`, which the server writes to the `saved_by` column of
//! every game row it saves and `mtg-admin replay-check` compares with it.
//!
//! The id is the content of `GIT_SHA` when the build is given one.
//! Otherwise it is `src-` and a hash of the files in `HASHED_PATHS`. The
//! image build has no git checkout, and two builds of the same files get
//! the same id that way.

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const COMMIT_ENV_VAR: &str = "GIT_SHA";
const BUILD_ID_VAR: &str = "MTG_BUILD_ID";
const SOURCE_ID_PREFIX: &str = "src-";
/// Relative to the package directory, which Cargo runs this script in. The
/// engine is in the list because a change to it can change how a saved game
/// replays.
const HASHED_PATHS: [&str; 6] = [
    "src",
    "build.rs",
    "Cargo.toml",
    "../Cargo.lock",
    "../engine/src",
    "../engine/Cargo.toml",
];

/// FNV-1a, 64 bits. The standard library hasher may change between Rust
/// versions, and the id is compared across builds.
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
/// Ends a path or the content of a file in the hash input, so that two
/// inputs with the same bytes and different boundaries hash differently.
const HASH_SEPARATOR: u8 = 0;

fn hash_bytes(hash: u64, bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .chain([&HASH_SEPARATOR])
        .fold(hash, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(FNV_PRIME)
        })
}

fn files_under(path: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    if !path.is_dir() {
        files.push(path.to_path_buf());
        return Ok(());
    }
    for entry in fs::read_dir(path)? {
        files_under(&entry?.path(), files)?;
    }
    Ok(())
}

/// Hashes the path and the content of every file, in the order of the
/// paths, so the result does not depend on the order a directory lists its
/// files in.
fn source_hash() -> io::Result<u64> {
    let mut files = Vec::new();
    for path in HASHED_PATHS {
        files_under(Path::new(path), &mut files)?;
    }
    files.sort();
    files.iter().try_fold(FNV_OFFSET_BASIS, |hash, file| {
        let hash = hash_bytes(hash, file.to_string_lossy().as_bytes());
        Ok(hash_bytes(hash, &fs::read(file)?))
    })
}

fn main() {
    println!("cargo:rerun-if-env-changed={COMMIT_ENV_VAR}");
    for path in HASHED_PATHS {
        println!("cargo:rerun-if-changed={path}");
    }
    let commit = env::var(COMMIT_ENV_VAR)
        .ok()
        .map(|commit| commit.trim().to_string())
        .filter(|commit| !commit.is_empty());
    let build_id = commit.unwrap_or_else(|| {
        let hash = source_hash().expect("the server sources can be read");
        format!("{SOURCE_ID_PREFIX}{hash:016x}")
    });
    println!("cargo:rustc-env={BUILD_ID_VAR}={build_id}");
}
