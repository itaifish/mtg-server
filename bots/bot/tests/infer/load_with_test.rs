//! `OrtModel::load_with` applies the caller's session settings to the load.

use std::path::Path;

use mtg_bot::infer::config::Device;
use mtg_bot::infer::error::LoadError;
use mtg_bot::infer::loader::files;
use mtg_bot::infer::ort_model::OrtModel;
use ort::session::builder::SessionBuilder;

use crate::support::environment;

const FIXTURE: &str = "fixtures/parity/fixture-u00000001";
const THREADS: usize = 1;
const REFUSAL: &str = "the caller refuses the session";

#[test]
fn a_session_with_one_thread_loads_the_same_network() {
    let path = Path::new(FIXTURE).join(files::MODEL);
    let (_, plain) = OrtModel::load(&environment(), &path, Device::Cpu).unwrap();
    let (_, configured) = OrtModel::load_with(
        &environment(),
        &path,
        Device::Cpu,
        |builder: SessionBuilder| {
            let builder = builder
                .with_intra_threads(THREADS)
                .map_err(|error| error.to_string())?;
            builder
                .with_inter_threads(THREADS)
                .map_err(|error| error.to_string())
        },
    )
    .unwrap();
    assert_eq!(configured, plain);
}

#[test]
fn an_error_from_the_settings_fails_the_load() {
    let path = Path::new(FIXTURE).join(files::MODEL);
    let result = OrtModel::load_with(&environment(), &path, Device::Cpu, |_| {
        Err(REFUSAL.to_owned())
    });
    let Err(LoadError::Runtime { message, .. }) = result else {
        panic!("the load did not fail with the settings' error");
    };
    assert_eq!(message, REFUSAL);
}
