use mtg_bots_contract::constants::{ENCODER_VERSION, ONNX_OPSET, SCHEMA_VERSION};
use mtg_bots_contract::ids::Lock;
use mtg_bots_contract::spec::{spec, spec_sha256, ENCODER_VERSION_LOCK};

const LOCK_VERSION_KEY: &str = "encoder_version";
const LOCK_SHA_KEY: &str = "spec_sha256";

fn lock_field(key: &str) -> String {
    ENCODER_VERSION_LOCK
        .lines()
        .find_map(|line| line.strip_prefix(key).map(|value| value.trim().to_owned()))
        .unwrap_or_else(|| panic!("encoder_version.lock has a {key} line"))
}

#[test]
fn the_versions_come_from_schema_json() {
    assert_eq!(SCHEMA_VERSION, spec().schema_version);
    assert_eq!(ENCODER_VERSION, spec().encoder_version);
    assert_eq!(ONNX_OPSET, spec().onnx.opset);
}

/// An edit to encoder.md or schema.json fails here until a person updates
/// encoder_version.lock, and bumps encoder_version when the edit changes
/// the encoding.
#[test]
fn the_lock_pins_the_encoder_version_and_the_spec_hash() {
    assert_eq!(lock_field(LOCK_VERSION_KEY), ENCODER_VERSION.to_string());
    assert_eq!(
        lock_field(LOCK_SHA_KEY),
        spec_sha256(),
        "encoder.md or schema.json changed; see encoder.md, Versions"
    );
}

#[test]
fn the_id_table_lock_format_parses() {
    let lock = Lock::parse("rows 3\nsha256 abc\n").expect("valid");
    assert_eq!((lock.rows, lock.sha256.as_str()), (3, "abc"));
    assert!(Lock::parse("rows x\nsha256 abc\n").is_err());
}
