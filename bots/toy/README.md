# Toy gate

`toy_gate.sh` runs every Experiment 1 path on one CPU host, with no AWS and Ruby Storm against
Esper Goryo's in all four seat-cells:

| Stage | What runs | What it checks |
|---|---|---|
| `build` | `cargo build --release -p mtg-bot`, `uv sync` for the learner (CPU torch) and this package | |
| `clone` | `CLONE_ACTORS` purposeful `mtg-bot actor` processes, `CLONE_GAMES_PER_ACTOR` games each, into `$TOY_WORK/data` | env faults, encoder overflows, refusals, upload failures, unmappable cloning games, leftover `.partial` shards |
| `bc` | `mtg-learner bc --device cpu` over those shards until no shard arrives for `IDLE_SECONDS`, then the `bc-final` tag | shard rejections by stamp, schema, mode and corruption |
| `selfplay` | `mtg-learner ppo --init-from <bc-final>`, `mtg-bot infer --device cpu` on 127.0.0.1, and `SELFPLAY_ACTORS` remote actors. After `KILL_AFTER_UPDATES` updates the learner and one actor get SIGKILL; both restart and the learner resumes to `SELFPLAY_TARGET_GAMES` | the actor and learner checks above, episodes dropped for lag, and the checkpoint swaps in `logs/infer.err` |
| `eval` | `mtg-bot eval` of the latest checkpoint in both seats, against the purposeful bot and against the random bot, `EVAL_BUNDLES` bundles per seat-cell, then `mtg-eval report` | |
| `parity` | `mtg-bot parity --devices cpu` on the latest checkpoint | |
| `ops` | `run.py plan`, and `run.py --dry-run --offline start` for every step | |

```bash
bots/toy/toy_gate.sh                 # every stage
bots/toy/toy_gate.sh selfplay eval   # some stages, after the earlier ones have run
```

`TOY_WORK` (default `~/.mtg-bots/toy`) holds `data/runs/<run-id>/`, laid out like the bucket,
`eval/` and `logs/`. Each checked stage writes `logs/<stage>-summary.json` from
`uv run mtg-toy check`, with the mean actor and learner rates.

This gate is not the spec's WP10 acceptance run, which trains PPO from random weights on two
decks of basic lands and vanilla creatures. It runs the real decks at the smallest sizes that
reach every code path, so its win rates say nothing about learning.

Checks: `uv run ruff format --check .`, `uv run ruff check .`, `uv run mypy --strict mtg_toy tests`
and `uv run pytest`.
