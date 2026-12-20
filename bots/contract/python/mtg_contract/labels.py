"""The labels of an episode that no model input may read, mirroring `labels.rs`. They are a
separate type from `ObsRow`, and `columnar.collate_batch` reads the observation columns only,
so a label cannot reach the ONNX inputs."""

from dataclasses import dataclass

from mtg_contract.spec import spec


@dataclass(frozen=True)
class PrivilegedLabels:
    """Both seats' list hashes and the `deck_ids.csv` rows the lists equal, if any."""

    list_sha256: bytes
    opponent_list_sha256: bytes
    preset: int | None
    opponent_preset: int | None

    def __post_init__(self) -> None:
        width = spec().constants.LIST_SHA256_BYTES
        if len(self.list_sha256) != width or len(self.opponent_list_sha256) != width:
            raise ValueError("a list hash is LIST_SHA256_BYTES long")
