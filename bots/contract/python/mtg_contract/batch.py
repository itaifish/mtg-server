"""One episode as one Arrow record batch, one row per decision, mirroring `batch.rs`.

The columns that repeat an episode-wide fact on every row are written from `Episode` and
checked row by row on read, so a batch that disagrees with itself is rejected. This is the
exact, slow path for tests and tools. The learner reads shards with `columnar.py`.
"""

from __future__ import annotations

from collections.abc import Sequence
from typing import Any

import pyarrow as pa

from mtg_contract.episode import (
    CheckpointId,
    ClonedSteps,
    Decision,
    Episode,
    EpisodeEnd,
    EpisodeGame,
    PolicyStep,
    PolicySteps,
    Steps,
    parse_opponent,
)
from mtg_contract.labels import PrivilegedLabels
from mtg_contract.names import ColumnName
from mtg_contract.schema import observation_schema, trajectory_schema
from mtg_contract.spec import spec
from mtg_contract.tensors import EncodedCandidate, ObsRow, Token

NOT_LAST_REWARD = 0.0

type Columns = dict[str, list[Any]]


class InconsistentColumnError(ValueError):
    def __init__(self, column: ColumnName, row: int) -> None:
        super().__init__(f"column {column.value!r} row {row} breaks the trajectory contract")


def _list_column(
    schema: pa.Schema, name: ColumnName, lengths: Sequence[int], flat: Sequence[Any]
) -> pa.Array[Any]:
    list_type = schema.field(name.value).type
    if not isinstance(list_type, pa.ListType):
        raise TypeError(f"column {name.value!r} is not a list")
    item_type = list_type.value_type
    offsets = [0]
    for length in lengths:
        offsets.append(offsets[-1] + length)
    items: pa.Array[Any]
    if isinstance(item_type, pa.FixedSizeListType):
        values = pa.array(flat, type=item_type.value_type)
        items = pa.FixedSizeListArray.from_arrays(values, type=item_type)
    else:
        items = pa.array(flat, type=item_type)
    return pa.ListArray.from_arrays(pa.array(offsets, type=pa.int32()), items, type=list_type)


def _observation_columns(
    schema: pa.Schema, rows: Sequence[ObsRow]
) -> dict[ColumnName, pa.Array[Any]]:
    tokens = [token for row in rows for token in row.tokens]
    candidates = [candidate for row in rows for candidate in row.candidates]
    token_lengths = [len(row.tokens) for row in rows]
    cand_lengths = [len(row.candidates) for row in rows]

    def tokens_list(name: ColumnName, flat: Sequence[Any]) -> pa.Array[Any]:
        return _list_column(schema, name, token_lengths, flat)

    def cand_list(name: ColumnName, flat: Sequence[Any]) -> pa.Array[Any]:
        return _list_column(schema, name, cand_lengths, flat)

    return {
        ColumnName.TOKENS_CAT: tokens_list(
            ColumnName.TOKENS_CAT, [v for t in tokens for v in t.cat]
        ),
        ColumnName.TOKENS_NUM: tokens_list(
            ColumnName.TOKENS_NUM, [v for t in tokens for v in t.num]
        ),
        ColumnName.CAND_KIND: cand_list(ColumnName.CAND_KIND, [c.kind for c in candidates]),
        ColumnName.CAND_CARD: cand_list(ColumnName.CAND_CARD, [c.card_code for c in candidates]),
        ColumnName.CAND_PART: cand_list(ColumnName.CAND_PART, [c.part for c in candidates]),
        ColumnName.CAND_REF: cand_list(
            ColumnName.CAND_REF, [v for c in candidates for v in c.ref_codes()]
        ),
        ColumnName.CAND_NUM: cand_list(ColumnName.CAND_NUM, [v for c in candidates for v in c.num]),
    }


def _ordered(schema: pa.Schema, columns: dict[ColumnName, pa.Array[Any]]) -> pa.RecordBatch:
    return pa.RecordBatch.from_arrays(
        [columns[ColumnName(name)] for name in schema.names], schema=schema
    )


def episode_to_batch(episode: Episode) -> pa.RecordBatch:
    game = episode.game
    decisions = episode.steps.decisions
    rows = len(decisions)
    last = rows - 1
    if isinstance(episode.steps, PolicySteps):
        logps: list[float | None] = [step.logp for step in episode.steps.steps]
        values = [step.value for step in episode.steps.steps]
    else:
        logps = [None] * rows
        values = [None] * rows
    end = episode.end
    checkpoint = None if episode.checkpoint is None else str(episode.checkpoint)
    labels = game.labels
    hash_type = pa.binary(spec().constants.LIST_SHA256_BYTES)
    columns: dict[ColumnName, pa.Array[Any]] = {
        ColumnName.EPISODE_ID: pa.array([game.id] * rows, type=pa.binary(len(game.id))),
        ColumnName.SEAT: pa.array([game.seat] * rows, type=pa.uint8()),
        ColumnName.STEP: pa.array(range(rows), type=pa.uint32()),
        ColumnName.GAME_STEP: pa.array([d.game_step for d in decisions], type=pa.uint32()),
        ColumnName.TURN: pa.array([d.turn for d in decisions], type=pa.uint16()),
        ColumnName.DECISION_KIND: pa.array([d.kind for d in decisions], type=pa.uint8()),
        ColumnName.LIST_SHA256: pa.array([labels.list_sha256] * rows, type=hash_type),
        ColumnName.OPPONENT_LIST_SHA256: pa.array(
            [labels.opponent_list_sha256] * rows, type=hash_type
        ),
        ColumnName.PRESET_DECK_ID: pa.array([labels.preset] * rows, type=pa.uint16()),
        ColumnName.OPPONENT_PRESET_DECK_ID: pa.array(
            [labels.opponent_preset] * rows, type=pa.uint16()
        ),
        ColumnName.GAME_SEED: pa.array([game.game_seed] * rows, type=pa.uint64()),
        ColumnName.POLICY_SEED: pa.array([game.policy_seed] * rows, type=pa.uint64()),
        ColumnName.ACTION: pa.array([d.action for d in decisions], type=pa.uint16()),
        ColumnName.BEHAVIOR_LOGP: pa.array(logps, type=pa.float32()),
        ColumnName.VALUE: pa.array(values, type=pa.float32()),
        ColumnName.REWARD: pa.array(
            [end.reward if row == last else NOT_LAST_REWARD for row in range(rows)],
            type=pa.float32(),
        ),
        ColumnName.TERMINAL: pa.array([row == last and end.terminal for row in range(rows)]),
        ColumnName.TURN_CAP: pa.array([row == last and end.turn_cap for row in range(rows)]),
        ColumnName.POLICY_VERSION: pa.array([episode.policy_version] * rows, type=pa.uint64()),
        ColumnName.CHECKPOINT_ID: pa.array([checkpoint] * rows, type=pa.utf8()),
        ColumnName.OPPONENT: pa.array([str(game.opponent)] * rows, type=pa.utf8()),
    }
    schema = trajectory_schema()
    columns |= _observation_columns(schema, [decision.obs for decision in decisions])
    return _ordered(schema, columns)


def observations_to_batch(rows: Sequence[ObsRow]) -> pa.RecordBatch:
    schema = observation_schema()
    return _ordered(schema, _observation_columns(schema, rows))


def _ref(code: int) -> int | None:
    return None if code == spec().constants.NO_REF else code


def _card(code: int) -> int | None:
    return None if code == 0 else code


def _observations(columns: Columns, rows: int) -> list[ObsRow]:
    observations = []
    for row in range(rows):
        tokens = tuple(
            Token(tuple(cat), tuple(num))
            for cat, num in zip(
                columns[ColumnName.TOKENS_CAT][row],
                columns[ColumnName.TOKENS_NUM][row],
                strict=True,
            )
        )
        candidates = tuple(
            EncodedCandidate(
                kind, _card(card), (_ref(refs[0]), _ref(refs[1])), tuple(num), part=part
            )
            for kind, card, part, refs, num in zip(
                columns[ColumnName.CAND_KIND][row],
                columns[ColumnName.CAND_CARD][row],
                columns[ColumnName.CAND_PART][row],
                columns[ColumnName.CAND_REF][row],
                columns[ColumnName.CAND_NUM][row],
                strict=True,
            )
        )
        observations.append(ObsRow(tokens, candidates))
    return observations


def batch_to_observations(batch: pa.RecordBatch) -> list[ObsRow]:
    columns: Columns = {name: batch.column(name).to_pylist() for name in batch.schema.names}
    return _observations(columns, batch.num_rows)


def _constant[T](name: ColumnName, values: Sequence[T]) -> T:
    for row, value in enumerate(values):
        if value != values[0]:
            raise InconsistentColumnError(name, row)
    return values[0]


def _int(columns: Columns, name: ColumnName) -> int:
    value = _constant(name, columns[name])
    if not isinstance(value, int):
        raise InconsistentColumnError(name, 0)
    return value


def _optional_int(columns: Columns, name: ColumnName) -> int | None:
    value = _constant(name, columns[name])
    if value is not None and not isinstance(value, int):
        raise InconsistentColumnError(name, 0)
    return value


def _bytes(columns: Columns, name: ColumnName) -> bytes:
    value = _constant(name, columns[name])
    if not isinstance(value, bytes):
        raise InconsistentColumnError(name, 0)
    return value


def _end(columns: Columns, rows: int) -> EpisodeEnd:
    last = rows - 1
    for row, step in enumerate(columns[ColumnName.STEP]):
        if step != row:
            raise InconsistentColumnError(ColumnName.STEP, row)
    for name in (ColumnName.REWARD, ColumnName.TERMINAL, ColumnName.TURN_CAP):
        for row in range(last):
            if columns[name][row]:
                raise InconsistentColumnError(name, row)
    return EpisodeEnd.from_flags(
        columns[ColumnName.REWARD][last],
        columns[ColumnName.TERMINAL][last],
        columns[ColumnName.TURN_CAP][last],
    )


def _steps(columns: Columns, decisions: tuple[Decision, ...]) -> Steps:
    text = _constant(ColumnName.CHECKPOINT_ID, columns[ColumnName.CHECKPOINT_ID])
    checkpoint = None if text is None else CheckpointId.parse(str(text))
    version = _constant(ColumnName.POLICY_VERSION, columns[ColumnName.POLICY_VERSION])
    if version != (None if checkpoint is None else checkpoint.policy_version):
        raise InconsistentColumnError(ColumnName.POLICY_VERSION, 0)
    logps = columns[ColumnName.BEHAVIOR_LOGP]
    values = columns[ColumnName.VALUE]
    if checkpoint is None:
        for row, (logp, value) in enumerate(zip(logps, values, strict=True)):
            if logp is not None or value is not None:
                raise InconsistentColumnError(ColumnName.BEHAVIOR_LOGP, row)
        return ClonedSteps(decisions)
    for row, logp in enumerate(logps):
        if logp is None:
            raise InconsistentColumnError(ColumnName.BEHAVIOR_LOGP, row)
    return PolicySteps(
        checkpoint,
        tuple(
            PolicyStep(decision, logp, value)
            for decision, logp, value in zip(decisions, logps, values, strict=True)
        ),
    )


def batch_to_episode(batch: pa.RecordBatch) -> Episode:
    """Reads one episode, and rejects a batch whose rows disagree or whose end is not last."""
    rows = batch.num_rows
    if rows == 0:
        raise ValueError("an episode needs at least one decision")
    if not batch.schema.remove_metadata().equals(trajectory_schema()):
        raise ValueError("the batch does not have the trajectory schema")
    columns: Columns = {name: batch.column(name).to_pylist() for name in batch.schema.names}
    end = _end(columns, rows)
    decisions = tuple(
        Decision(game_step, turn, kind, obs, action)
        for game_step, turn, kind, obs, action in zip(
            columns[ColumnName.GAME_STEP],
            columns[ColumnName.TURN],
            columns[ColumnName.DECISION_KIND],
            _observations(columns, rows),
            columns[ColumnName.ACTION],
            strict=True,
        )
    )
    episode_id = _constant(ColumnName.EPISODE_ID, columns[ColumnName.EPISODE_ID])
    if not isinstance(episode_id, bytes):
        raise InconsistentColumnError(ColumnName.EPISODE_ID, 0)
    game = EpisodeGame(
        id=episode_id,
        game_seed=_int(columns, ColumnName.GAME_SEED),
        policy_seed=_int(columns, ColumnName.POLICY_SEED),
        seat=_int(columns, ColumnName.SEAT),
        labels=PrivilegedLabels(
            list_sha256=_bytes(columns, ColumnName.LIST_SHA256),
            opponent_list_sha256=_bytes(columns, ColumnName.OPPONENT_LIST_SHA256),
            preset=_optional_int(columns, ColumnName.PRESET_DECK_ID),
            opponent_preset=_optional_int(columns, ColumnName.OPPONENT_PRESET_DECK_ID),
        ),
        opponent=parse_opponent(str(_constant(ColumnName.OPPONENT, columns[ColumnName.OPPONENT]))),
    )
    return Episode(game, _steps(columns, decisions), end)
