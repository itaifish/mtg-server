//! Constants generated from `schema.json` by the build script.
//! `ENCODER_VERSION` is the hex SHA-256 of `sha256(encoder.md) || sha256(schema.json)`.

include!(concat!(env!("OUT_DIR"), "/contract_constants.rs"));
