# Evaluation statistics

Package `mtg_eval`, a uv project that reads the evaluation result files `mtg-bot eval` writes
and the trajectory shards of `bots/contract`, and computes the Experiment 1 statistics and the
K1 to K5 report.

| Module | Contents |
|---|---|
| `records.py` | The result file: Parquet, one row per game, schema `RESULT_SCHEMA` |
| `uplift.py`, `probes.py` | Paired-seed uplift and probe gains with t intervals |
| `intervals/` | Fixed Bonferroni sizes, the normal-mixture planning boundary, the betting confidence sequence, the 250-bundle stop rule and its null simulation, and the exact Clopper-Pearson timeout gate |
| `pilot_error.py` | The probe-screened pilot term `P = max(U_X, U_Y) + H_rep`, the saturation and doubling checks, and `E_seat` |
| `elo/` | The offline Bradley-Terry fit and pool Elo on the MTG Elo Project scale, random bot pinned at 500 |
| `report/` | The report manifest, shard counts, the kill rules and `report.md` / `report.json` |

## Commands

From `bots/eval`: `uv run ruff format --check .`, `uv run ruff check .`,
`uv run mypy mtg_eval tests` and `uv run pytest`.

- `uv run mtg-eval report --manifest eval/<eval-id>/manifest.json --out eval/<eval-id>`
- `uv run mtg-eval plan --half-width 0.02 --alpha 0.025 --family 484`
- `uv run mtg-eval timeout-gate --events 15 --trials 2401`
- `uv run mtg-eval coverage --rate 0.6 --alpha 0.05 --half-width 0.02 --max-bundles 20000 --repetitions 300 --planned-count 14949`
- `uv run mtg-eval uplift` and `uv run mtg-eval elo` read result files directly.

## Report manifest

`FORMATS.md` gives the exact format of every file below.

Paths are relative to the manifest. Every key but `eval_id` is optional, and a rule with no
input reports `not_measured`.

```json
{
  "eval_id": "exp1-final",
  "pilot": "checkpoint:exp1-u00000200",
  "baseline": "bot:purposeful@1",
  "results": ["results.parquet"],
  "shards": ["../../runs/exp1/shards"],
  "unit_costs": "u.json",
  "spend": "spend.json",
  "tests": "tests.json",
  "actor_faults": "faults.json",
  "probes": [{"probe_deck": 8, "other_deck": 22,
              "at_1m": {"probe": "checkpoint:...", "main": "checkpoint:..."},
              "at_2m": {"probe": "checkpoint:...", "main": "checkpoint:..."}}],
  "elo": {"anchor": "bot:random@1", "resamples": 1000}
}
```

- `u.json`: `decisions`, `trained`, `inferred`, `core_games`, `gpu_price` and `core_price`,
  with prices that already include the 1.1 Spot margin. The report computes `U` from them.
- `spend.json`: a list of `{"step": "3", "cumulative": 21.4}`, one per finished step.
- `tests.json`: each leak, parity and oracle test name mapped to `true` or `false`.
- `faults.json`: actor `refusals` and `oracle_faults`. Their decisions are the shard rows.
