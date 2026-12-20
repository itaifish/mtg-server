"""The integer versions, and the spec hash `encoder_version.lock` pins next to `encoder_version`."""

import hashlib

from mtg_contract.spec import ENCODER_PATH, ENCODER_VERSION_LOCK, SCHEMA_PATH, spec

LOCK_VERSION_KEY = "encoder_version"
LOCK_SHA_KEY = "spec_sha256"

ENCODER_VERSION = spec().encoder_version
FEATURES_VERSION = spec().features_version
SCHEMA_VERSION = spec().schema_version


def spec_sha256(encoder: bytes, schema: bytes) -> str:
    """The hex SHA-256 of `sha256(encoder.md) || sha256(schema.json)`."""
    inner = hashlib.sha256(encoder).digest() + hashlib.sha256(schema).digest()
    return hashlib.sha256(inner).hexdigest()


def local_spec_sha256() -> str:
    return spec_sha256(ENCODER_PATH.read_bytes(), SCHEMA_PATH.read_bytes())


def read_lock() -> dict[str, str]:
    return dict(line.split(" ", 1) for line in ENCODER_VERSION_LOCK.read_text().splitlines())
