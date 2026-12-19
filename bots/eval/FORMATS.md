# Evaluation input formats

These are the files `mtg-eval report` reads. `mtg-bot eval` (WP4) writes the result files, and
run control (WP9) writes `u.json` and `spend.json`. The report manifest in `README.md` names each
file, and its paths are relative to the manifest. Every file but the result files is optional:
a kill rule with no input reports `not_measured`.

## Result files

Parquet, one row per evaluation game. `records.py` defines the schema as `RESULT_SCHEMA`, and
the reader rejects a table whose schema differs from it in any column, type or nullability.
Schema metadata is ignored. A result set may span several files, and the report keeps only the
rows whose `eval_id` is the manifest's.

| Column | Arrow type | Nullable | Meaning |
|---|---|---|---|
| `eval_id` | utf8 | no | The evaluation, such as `exp1-final` |
| `play_deck` | uint16 | no | The deck id (`bots/contract/deck_ids.csv`) of the seat on the play |
| `draw_deck` | uint16 | no | The deck id of the seat on the draw |
| `bundle` | uint32 | no | The seed bundle number within the seat-cell |
| `game_seed` | uint64 | no | The engine seed of the game |
| `play_player` | utf8 | no | The player on the play: a checkpoint id such as `exp1-u00000200`, or a bot label such as `bot:purposeful@1` |
| `draw_player` | utf8 | no | The player on the draw, in the same form |
| `result` | utf8 | no | One of `play_win`, `draw_win`, `draw`, `timeout` |
| `turns` | uint16 | no | Turns played |
| `play_decisions` | uint32 | no | Decisions the player on the play made |
| `draw_decisions` | uint32 | no | Decisions the player on the draw made |
| `refusals` | uint32 | no | Requests the inference service refused in this game |
| `oracle_faults` | uint32 | no | Oracle faults in this game |

A seat-cell is the pair (`play_deck`, `draw_deck`). Within one seat-cell and bundle, a pairing of
`play_player` and `draw_player` plays at most one game. A second such game is an error.
`timeout` is a game stopped at the turn cap. It scores as a draw, and the Clopper-Pearson gate
counts it.

## `u.json`

One JSON object. Every value is a number. The report computes `U`, dollars per million self-play
games, from it (`report/unit_cost.py`).

| Key | Meaning |
|---|---|
| `decisions` | `d`, policy decisions per seat per game |
| `trained` | `T`, decisions trained per second per L4 |
| `inferred` | `I`, decisions inferred per second per L4 |
| `core_games` | `g_core`, encoded games per second per Graviton core |
| `gpu_price` | Dollars per L4 hour, with the 1.1 Spot margin already applied |
| `core_price` | Dollars per Graviton core hour, with the 1.1 Spot margin already applied |

```json
{"decisions": 180, "trained": 40000, "inferred": 60000, "core_games": 12.5,
 "gpu_price": 0.506, "core_price": 0.0233}
```

## `spend.json`

A JSON array with one entry per finished step, in any order. `step` is a string, and it must be
one of `0`, `1`, `2`, `3`, `4`, `5`, `6a`, `6b`, `7`; any other step fails the report.
`cumulative` is the run's total spend in dollars when that step ended. K4 fires when an entry
reaches $200, or when a step ends above its cumulative cap (`STEP_CAPS` in `report/kill_rules.py`).

```json
[{"step": "1", "cumulative": 3.2}, {"step": "2", "cumulative": 11.9}]
```

## `tests.json`

A JSON object that maps each leak, parity and oracle test name to `true` (passed) or `false`
(failed). Any other value fails the report. K5 fires on any `false`.

```json
{"leak/hidden-hand": true, "parity/exp1-u00000200": true, "oracle/boros-vs-tron": true}
```

## `faults.json`

A JSON object with the actors' integer counts over the self-play run. The decisions they are
counted against are the rows of the shards the manifest names, so the file holds no decision
count.

| Key | Meaning |
|---|---|
| `refusals` | Act requests the inference service refused |
| `oracle_faults` | Oracle faults |

```json
{"refusals": 0, "oracle_faults": 2}
```

K5 adds these counts to the `refusals` and `oracle_faults` columns of the result files. The
decisions are the result files' `play_decisions` and `draw_decisions` plus the shard rows. K5
fires when refusals plus oracle faults exceed 1 per 10,000 of those decisions.
