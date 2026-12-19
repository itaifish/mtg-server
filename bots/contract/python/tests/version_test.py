from mtg_contract.version import (
    ENCODER_VERSION,
    LOCK_SHA_KEY,
    LOCK_VERSION_KEY,
    local_spec_sha256,
    read_lock,
)


def test_the_lock_pins_the_encoder_version_and_the_spec_hash() -> None:
    """An edit to encoder.md or schema.json fails here until encoder_version.lock is updated."""
    lock = read_lock()
    assert lock[LOCK_VERSION_KEY] == str(ENCODER_VERSION)
    assert lock[LOCK_SHA_KEY] == local_spec_sha256()
