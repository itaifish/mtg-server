"""CloudWatch embedded metric format records, as `mtg-bot actor` and `mtg-learner` print them.

A record is one JSON object per line with an `_aws` key. Other lines in a log are skipped.
"""

from __future__ import annotations

import json
from collections import Counter
from collections.abc import Iterable
from pathlib import Path
from typing import Final

EMF_KEY: Final = "_aws"

type Record = dict[str, float]


def parse_line(line: str) -> Record | None:
    """The numeric fields of an EMF record, or None for any other line."""
    try:
        raw = json.loads(line)
    except json.JSONDecodeError:
        return None
    if not isinstance(raw, dict) or EMF_KEY not in raw:
        return None
    return {
        key: float(value)
        for key, value in raw.items()
        if isinstance(value, int | float) and not isinstance(value, bool)
    }


def read_records(paths: Iterable[Path]) -> list[Record]:
    records: list[Record] = []
    for path in paths:
        for line in path.read_text().splitlines():
            record = parse_line(line)
            if record is not None:
                records.append(record)
    return records


def totals(records: Iterable[Record], names: Iterable[str]) -> Counter[str]:
    """The sum of each named counter over the records. A record without one counts 0."""
    wanted = tuple(names)
    summed: Counter[str] = Counter(dict.fromkeys(wanted, 0))
    for record in records:
        for name in wanted:
            summed[name] += int(record.get(name, 0))
    return summed


def mean(records: Iterable[Record], name: str) -> float | None:
    """The mean of a rate over the records that carry it."""
    values = [record[name] for record in records if name in record]
    return sum(values) / len(values) if values else None


def final(records: Iterable[Record]) -> Record:
    """Each field's value in the last record that carries it. `mtg-learner` counters run up over
    a process, so the final record of one log holds that process's totals."""
    merged: Record = {}
    for record in records:
        merged |= record
    return merged


def last(records: Iterable[Record], name: str) -> float | None:
    """The value of a gauge in the last record that carries it."""
    value: float | None = None
    for record in records:
        if name in record:
            value = record[name]
    return value
