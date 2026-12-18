"""One episode as one Arrow record batch, one row per decision, mirroring `batch.rs`.

The columns that repeat an episode-wide fact on every row are written from `Episode` and
checked row by row on read, so a batch that disagrees with itself is rejected.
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
)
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
    return {
        ColumnName.DECK_ID: pa.array([row.deck for row in rows], type=pa.uint16()),
        ColumnName.TOKENS_CAT: _list_column(
            schema, ColumnName.TOKENS_CAT, token_lengths, [v for t in tokens for v in t.cat]
        ),
        ColumnName.TOKENS_NUM: _list_column(
            schema, ColumnName.TOKENS_NUM, token_lengths, [v for t in tokens for v in t.num]
        ),
        ColumnName.CAND_KIND: _list_column(
            schema, ColumnName.CAND_KIND, cand_lengths, [c.kind for c in candidates]
        ),
        ColumnName.CAND_REF: _list_column(
            schema,
            ColumnName.CAND_REF,
            cand_lengths,
            [v for c in candidates for v in c.ref_codes()],
        ),
        ColumnName.CAND_NUM: _list_column(
            schema, ColumnName.CAND_NUM, cand_lengths, [v for c in candidates for v in c.num]
        ),
    }


def _checkpoint_column(checkpoint: CheckpointId | None, rows: int) -> pa.Array[Any]:
    text = None if checkpoint is None else str(checkpoint)
    return pa.array([text] * rows, type=pa.utf8()).dictionary_encode()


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
    columns: dict[ColumnName, pa.Array[Any]] = {
        ColumnName.EPISODE_ID: pa.array([game.id] * rows, type=pa.binary(len(game.id))),
        ColumnName.SEAT: pa.array([game.seat] * rows, type=pa.uint8()),
        ColumnName.STEP: pa.array(range(rows), type=pa.uint32()),
        ColumnName.TURN: pa.array([d.turn for d in decisions], type=pa.uint16()),
        ColumnName.DECISION_KIND: pa.array([d.kind for d in decisions], type=pa.uint8()),
        ColumnName.OPPONENT_DECK_ID: pa.array([game.opponent_deck] * rows, type=pa.uint16()),
        ColumnName.SEED: pa.array([game.seed] * rows, type=pa.uint64()),
        ColumnName.ACTION: pa.array([d.action for d in decisions], type=pa.uint16()),
        ColumnName.BEHAVIOR_LOGP: pa.array(logps, type=pa.float32()),
        ColumnName.VALUE: pa.array(values, type=pa.float32()),
        ColumnName.REWARD: pa.array(
            [end.reward if row == last else NOT_LAST_REWARD for row in range(rows)],
            type=pa.float32(),
        ),
        ColumnName.TERMINAL: pa.array([row == last and end.terminal for row in range(rows)]),
        ColumnName.TRUNCATED: pa.array([row == last and end.truncated for row in range(rows)]),
        ColumnName.POLICY_VERSION: pa.array([episode.policy_version] * rows, type=pa.uint64()),
        ColumnName.CHECKPOINT_ID: _checkpoint_column(episode.checkpoint, rows),
        ColumnName.OPPONENT_CHECKPOINT_ID: _checkpoint_column(game.opponent_checkpoint, rows),
    }
    schema = trajectory_schema()
    columns |= _observation_columns(schema, [d.obs for d in decisions])
    return pa.RecordBatch.from_arrays(
        [columns[ColumnName(name)] for name in schema.names], schema=schema
    )


def observations_to_batch(rows: Sequence[ObsRow]) -> pa.RecordBatch:
    schema = observation_schema()
    columns = _observation_columns(schema, rows)
    return pa.RecordBatch.from_arrays(
        [columns[ColumnName(name)] for name in schema.names], schema=schema
    )


def _ref(code: int) -> int | None:
    return None if code == spec().constants.NO_REF else code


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
            EncodedCandidate(kind, (_ref(refs[0]), _ref(refs[1])), tuple(num))
            for kind, refs, num in zip(
                columns[ColumnName.CAND_KIND][row],
                columns[ColumnName.CAND_REF][row],
                columns[ColumnName.CAND_NUM][row],
                strict=True,
            )
        )
        observations.append(ObsRow(columns[ColumnName.DECK_ID][row], tokens, candidates))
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


def _checkpoint(columns: Columns, name: ColumnName) -> CheckpointId | None:
    text = _constant(name, columns[name])
    return None if text is None else CheckpointId.parse(str(text))


def _end(columns: Columns, rows: int) -> EpisodeEnd:
    last = rows - 1
    for row, step in enumerate(columns[ColumnName.STEP]):
        if step != row:
            raise InconsistentColumnError(ColumnName.STEP, row)
    for name in (ColumnName.REWARD, ColumnName.TERMINAL, ColumnName.TRUNCATED):
        for row in range(last):
            if columns[name][row]:
                raise InconsistentColumnError(name, row)
    return EpisodeEnd.from_flags(
        columns[ColumnName.REWARD][last],
        columns[ColumnName.TERMINAL][last],
        columns[ColumnName.TRUNCATED][last],
    )


def _steps(columns: Columns, decisions: tuple[Decision, ...]) -> Steps:
    checkpoint = _checkpoint(columns, ColumnName.CHECKPOINT_ID)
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
        Decision(turn, kind, obs, action)
        for turn, kind, obs, action in zip(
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
        seed=_int(columns, ColumnName.SEED),
        seat=_int(columns, ColumnName.SEAT),
        deck=_int(columns, ColumnName.DECK_ID),
        opponent_deck=_int(columns, ColumnName.OPPONENT_DECK_ID),
        opponent_checkpoint=_checkpoint(columns, ColumnName.OPPONENT_CHECKPOINT_ID),
    )
    episode = Episode(game, _steps(columns, decisions), end)
    if episode.policy_version != _int(columns, ColumnName.POLICY_VERSION):
        raise InconsistentColumnError(ColumnName.POLICY_VERSION, 0)
    return episode
