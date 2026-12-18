"""`ENCODER_VERSION`: the hex SHA-256 of `sha256(encoder.md) || sha256(schema.json)`."""

import hashlib

from mtg_contract.spec import ENCODER_PATH, SCHEMA_PATH


def encoder_version(encoder: bytes, schema: bytes) -> str:
    return hashlib.sha256(
        hashlib.sha256(encoder).digest() + hashlib.sha256(schema).digest()
    ).hexdigest()


ENCODER_VERSION = encoder_version(ENCODER_PATH.read_bytes(), SCHEMA_PATH.read_bytes())
