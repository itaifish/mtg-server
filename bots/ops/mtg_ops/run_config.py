"""The run JSON in SSM parameter `/mtg-bots/exp1/run`. Every host unit reads it when it starts."""

from __future__ import annotations

import json
from dataclasses import dataclass, field
from enum import StrEnum
from typing import Any

from mtg_ops.stack import STACK


class RunKey(StrEnum):
    RUN_ID = "run_id"
    IMAGE_TAG = "image_tag"
    LEARNER_ARGS = "learner_args"
    INFER_ARGS = "infer_args"
    ACTOR_ARGS = "actor_args"
    RESTORE = "restore"
    CHECKPOINT_ID = "checkpoint_id"


@dataclass(frozen=True)
class Restore:
    """A checkpoint of another run that the GPU host copies from S3 before the learner starts."""

    run_id: str
    checkpoint_id: str

    def to_dict(self) -> dict[str, str]:
        return {RunKey.RUN_ID: self.run_id, RunKey.CHECKPOINT_ID: self.checkpoint_id}


@dataclass(frozen=True)
class RunConfig:
    run_id: str
    image_tag: str
    learner_args: tuple[str, ...] = ()
    infer_args: tuple[str, ...] = ()
    actor_args: tuple[str, ...] = ()
    restore: tuple[Restore, ...] = field(default=())

    @classmethod
    def idle(cls) -> RunConfig:
        return cls(STACK.idle_run_id, STACK.idle_run_id)

    @property
    def is_idle(self) -> bool:
        return self.run_id == STACK.idle_run_id

    def to_json(self) -> str:
        raw: dict[str, Any] = {
            RunKey.RUN_ID: self.run_id,
            RunKey.IMAGE_TAG: self.image_tag,
            RunKey.LEARNER_ARGS: list(self.learner_args),
            RunKey.INFER_ARGS: list(self.infer_args),
            RunKey.ACTOR_ARGS: list(self.actor_args),
            RunKey.RESTORE: [entry.to_dict() for entry in self.restore],
        }
        return json.dumps(raw, separators=(",", ":"))

    @classmethod
    def from_json(cls, text: str) -> RunConfig:
        raw = json.loads(text)
        return cls(
            run_id=str(raw[RunKey.RUN_ID]),
            image_tag=str(raw[RunKey.IMAGE_TAG]),
            learner_args=tuple(str(arg) for arg in raw[RunKey.LEARNER_ARGS]),
            infer_args=tuple(str(arg) for arg in raw[RunKey.INFER_ARGS]),
            actor_args=tuple(str(arg) for arg in raw[RunKey.ACTOR_ARGS]),
            restore=tuple(
                Restore(str(entry[RunKey.RUN_ID]), str(entry[RunKey.CHECKPOINT_ID]))
                for entry in raw.get(RunKey.RESTORE, [])
            ),
        )
