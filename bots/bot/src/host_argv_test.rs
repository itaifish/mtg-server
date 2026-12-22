//! Parses every `mtg-bot` command line that the GPU and actor hosts start,
//! as `bots/ops/tests/host_argv_test.py` records them.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use clap::{CommandFactory, Parser};
use serde::Deserialize;

use crate::cli::actor::{cells, mode};
use crate::{Cli, Command};

/// Read at run time, since the image builds of this crate leave `bots/ops`
/// out of their context.
const FIXTURE: &str = "../ops/tests/fixtures/host_argv.json";
const BINARY: &str = "mtg-bot";

#[derive(Deserialize)]
struct Container {
    env: BTreeMap<String, String>,
    argv: Vec<String>,
}

#[derive(Deserialize)]
struct Workloads {
    infer: Container,
    actor: Container,
}

#[derive(Deserialize)]
struct Ladder {
    argv: Vec<String>,
}

#[derive(Deserialize)]
struct Fixture {
    runs: BTreeMap<String, Workloads>,
    ladder: Ladder,
}

fn fixture() -> Fixture {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE);
    let text = fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
    serde_json::from_str(&text).expect("the host command line fixture is valid JSON")
}

/// The command line with each variable the container sets passed as the
/// flag that reads it. Clap reads the variable only when the flag is absent,
/// so the two parse the same, and the test leaves the process environment
/// alone.
fn command_line(container: &Container) -> Vec<String> {
    let subcommand = &container.argv[0];
    let cli = Cli::command();
    let parsed = cli
        .find_subcommand(subcommand)
        .unwrap_or_else(|| panic!("mtg-bot has no {subcommand} subcommand"));
    let mut line = vec![BINARY.to_owned()];
    line.extend(container.argv.iter().cloned());
    for arg in parsed.get_arguments() {
        let (Some(variable), Some(long)) = (arg.get_env(), arg.get_long()) else {
            continue;
        };
        let flag = format!("--{long}");
        let value = variable.to_str().and_then(|name| container.env.get(name));
        if let Some(value) = value {
            if !container.argv.contains(&flag) {
                line.extend([flag, value.clone()]);
            }
        }
    }
    line
}

fn parse(name: &str, line: &[String]) -> Command {
    Cli::try_parse_from(line)
        .unwrap_or_else(|error| panic!("{name}: {line:?} does not parse: {error}"))
        .command
}

#[test]
fn every_inference_command_line_parses_to_a_private_address() {
    for (name, run) in fixture().runs {
        let Command::Infer(args) = parse(&name, &command_line(&run.infer)) else {
            panic!("{name}: the inference host does not start mtg-bot infer");
        };
        args.config()
            .unwrap_or_else(|error| panic!("{name}: {error:#}"));
    }
}

#[test]
fn every_actor_command_line_parses_to_a_mode_and_seat_cells() {
    for (name, run) in fixture().runs {
        let Command::Actor(args) = parse(&name, &command_line(&run.actor)) else {
            panic!("{name}: the actor host does not start mtg-bot actor");
        };
        mode(&args).unwrap_or_else(|error| panic!("{name}: {error:#}"));
        cells(&args).unwrap_or_else(|error| panic!("{name}: {error:#}"));
    }
}

#[test]
fn the_ladder_command_line_parses() {
    let ladder = fixture().ladder;
    let mut line = vec![BINARY.to_owned()];
    line.extend(ladder.argv);
    let Command::Eval(_) = parse("ladder", &line) else {
        panic!("the ladder does not start mtg-bot eval");
    };
}
