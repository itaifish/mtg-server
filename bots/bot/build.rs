use std::env;
use std::fmt::Write;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const PROTO_DIR: &str = "../contract";
const PROTO_FILE: &str = "policy.proto";
const SCENARIO_DIR: &str = "scenarios";
const SCENARIO_EXTENSION: &str = "scenario";
const SCENARIO_SOURCE: &str = "scenarios.rs";
const RECIPE_FILE: &str = "recipes.txt";
/// Cargo sets this variable for a build with the `scenarios` feature.
const SCENARIOS_FEATURE: &str = "CARGO_FEATURE_SCENARIOS";

/// Writes `FILES`, the name and text of every line scenario file in name
/// order, and `RECIPES`, the text of the recipe file, for
/// `src/scenario/set.rs`.
fn embed_scenarios() -> io::Result<()> {
    println!("cargo:rerun-if-changed={SCENARIO_DIR}");
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").map_err(io::Error::other)?);
    let dir = root.join(SCENARIO_DIR);
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<io::Result<_>>()?;
    files.retain(|path| {
        path.extension()
            .is_some_and(|ext| ext == SCENARIO_EXTENSION)
    });
    files.sort();
    let mut source = String::from("const FILES: &[(&str, &str)] = &[\n");
    for path in &files {
        let name = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .ok_or_else(|| io::Error::other(format!("{} has no UTF-8 name", path.display())))?;
        writeln!(source, "    ({name:?}, include_str!({path:?})),").map_err(io::Error::other)?;
    }
    source.push_str("];\n");
    let recipes = dir.join(RECIPE_FILE);
    writeln!(source, "const RECIPES: &str = include_str!({recipes:?});")
        .map_err(io::Error::other)?;
    let out = env::var("OUT_DIR").map_err(io::Error::other)?;
    fs::write(Path::new(&out).join(SCENARIO_SOURCE), source)
}

fn main() -> io::Result<()> {
    println!("cargo:rerun-if-changed={PROTO_DIR}/{PROTO_FILE}");
    if env::var_os(SCENARIOS_FEATURE).is_some() {
        embed_scenarios()?;
    }
    let descriptors = protox::compile([PROTO_FILE], [PROTO_DIR]).map_err(io::Error::other)?;
    tonic_prost_build::configure()
        .build_client(true)
        .build_server(true)
        .compile_fds(descriptors)
}
