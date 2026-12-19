# mtg-bot

The bot binary of Experiment 1: actors, the inference service, evaluation games, the parity gate
and the environment benchmark. `EXPERIMENT-1-SPEC.md` work packages WP4, WP6 and WP7.

ONNX Runtime is loaded at run time. `scripts/onnxruntime.sh cpu` installs the CPU library the
tests and the CPU subcommands use and prints its path. Pass it as `--onnxruntime` or
`ORT_DYLIB_PATH`.

## Subcommands

| Command | What it does |
|---|---|
| `mtg-bot actor --run-id <id> --policy remote` | Self-play: 128 games at once, checkpoint seats answered by `mtg-bot infer` at `--endpoint`. Writes shards and episode logs. |
| `mtg-bot actor --run-id <id> --policy purposeful` | Behavior cloning: the purposeful bot in both seats, every sub-point a cloning row. |
| `mtg-bot actor --run-id <id> --mode probe --probe-deck ruby-storm --probe-opponent checkpoint:<id>` | A probe: the latest checkpoint of the probe run against a frozen pilot, only the probe seat recorded. |
| `mtg-bot bench-env --seconds 450 --threads <cores>` | The Step 2 actor benchmark, `--seconds` on each seat-cell: `g_core`, `d`, decisions per seat, forced and macro shares, oracle nodes, token and candidate histograms, bytes per encoded game. |
| `mtg-bot bench-infer --checkpoint <dir> --device cuda --batch 256` | The Step 2 inference benchmark: the checkpoint's network on batches of its parity rows, decisions per second and p50 and p99 run latency per batch size. |
| `mtg-bot eval --manifest eval/<eval-id>/manifest.json` | Paired-seed bundles between checkpoints and bots, written as the Parquet result file `bots/eval` reads. `src/eval/manifest.rs` documents the manifest. |
| `mtg-bot parity --checkpoint <dir>` | Checks `policy.onnx` on the CPU, and on CUDA when the host has it, against `parity.arrow` and `golden.arrow`. Exit code 0 passes. |
| `mtg-bot golden --out parity/<encoder-version>/golden.arrow` | The 4,096-row golden observation set from the environment's fuzz games. |
| `mtg-bot infer --bind <private ip>` | The inference service. |

Actor flags fall back to the variables the WP9 host sets: `MTG_BOTS_RUN_ID`,
`MTG_BOTS_ACTOR_ID`, `MTG_BOTS_INFER_ENDPOINT`, `MTG_BOTS_BUCKET` and `MTG_BOTS_DATA_DIR`. The
host reads `/mtg-bots/exp1/run` and passes its `actor_args`. Without `--bucket` the actor writes
under `--data-dir`, laid out like the bucket.

## Store layout

```
runs/<run-id>/shards/yyyy/MM/dd/<actor-id>-<seq>.arrows     tag mtg-bots-data=shard
runs/<run-id>/episodes/yyyy/MM/dd/<actor-id>-<seq>.zst      tag mtg-bots-data=episode
runs/<run-id>/checkpoints/latest.json, past_pool.json       read by the actor
```

A shard is an Arrow IPC stream with zstd buffers, one record batch per episode. It closes after
256 episodes or 30 seconds. The episode log holds one JSON line per game: the episode id, game
seed, decks, players, result and the engine action log. `<seq>` is the actor's start time in
milliseconds times 1,000,000 plus the shards it closed before, so a restarted actor never reuses
a key.

On SIGTERM, SIGINT or a Spot notice (IMDSv2, polled every 5 seconds) the actor starts no new
game, plays the games in flight for up to `--drain-seconds` (45 by default), drops the ones still
running, and flushes the open shard.

## Fixtures

- `fixtures/parity/v2/golden.arrow`: 128 golden rows, written by
  `mtg-bot golden --rows 128 --out bots/bot/fixtures/parity/v2/golden.arrow`.
- `fixtures/parity/fixture-u00000001/`: a random-weight PolicyNet (d_model 16) exported by the
  learner, with its PyTorch outputs on those rows, and `policy_perturbed.onnx` with one
  value-head bias raised by 1e-2. `scripts/make_parity_fixture.py` writes it.

Regenerate both after a contract change that bumps `encoder_version`.
