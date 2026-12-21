"""Writes progress records to S3 and CloudWatch, and reads them back for `run.py progress`.

S3 has no append, so a write reads the object and puts it back with the new line. `run.py
watch` is the only writer of a run's progress and ratings files.
"""

from __future__ import annotations

from collections.abc import Callable

from mtg_ops.cloud import Cloud
from mtg_ops.progress_record import ProgressRecord
from mtg_ops.stack import STACK
from mtg_ops.steps import PATHS

NEWLINE = b"\n"


def append_line(cloud: Cloud, key: str, line: str, data_tag: str) -> None:
    current = cloud.read_object(key) or b""
    if current and not current.endswith(NEWLINE):
        current += NEWLINE
    cloud.put_object(key, current + line.encode() + NEWLINE, data_tag)


def read_lines(cloud: Cloud, key: str) -> list[str]:
    body = cloud.read_object(key)
    return [] if body is None else [line for line in body.decode().splitlines() if line.strip()]


class ProgressLog:
    def __init__(self, cloud: Cloud, printer: Callable[[str], None]) -> None:
        self.cloud = cloud
        self.say = printer

    def append(self, record: ProgressRecord) -> None:
        append_line(
            self.cloud,
            PATHS.s3_progress(record.run_id),
            record.to_json(),
            STACK.progress_data_tag,
        )
        self.cloud.put_log_event(
            STACK.progress_log_group, record.run_id, record.emf(), record.timestamp
        )
        self.say(record.summary())

    def latest(self, run_id: str, count: int) -> list[ProgressRecord]:
        lines = read_lines(self.cloud, PATHS.s3_progress(run_id))
        return [ProgressRecord.from_json(line) for line in lines[-count:]] if count > 0 else []
