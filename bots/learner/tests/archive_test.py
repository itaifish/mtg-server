from dataclasses import dataclass, field

from mtg_learner.archive import STATE_FILE, DiskOnly, S3Archive
from mtg_learner.s3_store import S3Location

BUCKET = "bucket"
PREFIX = "runs/run/checkpoints/"
CHECKPOINT = "run-u00000004"
FILES = {"policy.onnx": 41, "parity.arrow": 5, STATE_FILE: 100}


@dataclass
class FakeSizes:
    objects: dict[str, int] = field(default_factory=dict)
    asked: list[tuple[str, str]] = field(default_factory=list)

    def sizes(self, bucket: str, prefix: str) -> dict[str, int]:
        self.asked.append((bucket, prefix))
        return {key: size for key, size in self.objects.items() if key.startswith(prefix)}


def _archive(objects: dict[str, int]) -> tuple[S3Archive, FakeSizes]:
    sizes = FakeSizes(objects)
    return S3Archive(S3Location.parse(f"s3://{BUCKET}/{PREFIX}"), sizes), sizes


def _uploaded(files: dict[str, int], checkpoint: str = CHECKPOINT) -> dict[str, int]:
    return {f"{PREFIX}{checkpoint}/{name}": size for name, size in files.items()}


def test_s3_holds_a_checkpoint_whose_files_all_match() -> None:
    archive, sizes = _archive(_uploaded(FILES))
    assert archive.holds(CHECKPOINT, FILES)
    assert sizes.asked == [(BUCKET, f"{PREFIX}{CHECKPOINT}/")]


def test_a_checkpoint_not_yet_in_s3_is_not_held() -> None:
    archive, _ = _archive({})
    assert not archive.holds(CHECKPOINT, FILES)


def test_a_missing_file_or_a_partial_upload_is_not_held() -> None:
    missing = {name: size for name, size in FILES.items() if name != STATE_FILE}
    archive, _ = _archive(_uploaded(missing))
    assert not archive.holds(CHECKPOINT, FILES)
    archive, _ = _archive(_uploaded(FILES | {STATE_FILE: 1}))
    assert not archive.holds(CHECKPOINT, FILES)


def test_another_checkpoint_with_a_longer_id_does_not_count() -> None:
    archive, _ = _archive(_uploaded(FILES, f"{CHECKPOINT}0"))
    assert not archive.holds(CHECKPOINT, FILES)


def test_an_empty_directory_is_not_held() -> None:
    archive, _ = _archive(_uploaded(FILES))
    assert not archive.holds(CHECKPOINT, {})


def test_without_a_bucket_only_policy_only_checkpoints_may_go() -> None:
    policy_only = {name: size for name, size in FILES.items() if name != STATE_FILE}
    assert DiskOnly().holds(CHECKPOINT, policy_only)
    assert not DiskOnly().holds(CHECKPOINT, FILES)
