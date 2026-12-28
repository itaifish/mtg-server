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
runs/<run-id>/checkpoints/past_pool.json                    read by the actor
runs/<run-id>/checkpoints/<checkpoint-id>/cursor.json       read by a throttled actor
```

A shard is an Arrow IPC stream with zstd buffers, one record batch per episode. It closes after
256 episodes or 30 seconds. The episode log holds one JSON line per game: the episode id, game
seed, decks, players, result, final life totals and the engine action log. `<seq>` is the actor's start time in
milliseconds times 1,000,000 plus the shards it closed before, so a restarted actor never reuses
a key.

With `--max-unread-rows <rows>` (`MTG_BOTS_MAX_UNREAD_ROWS`) a self-play actor waits for the
learner. Every 5 seconds it reads the learner's cursor from the checkpoint `latest.json` names,
and counts the rows of the shards it wrote that the cursor has not consumed. Past the limit it starts no
new game, plays the games in flight to the end, and starts games again once the learner has read
enough. A game in flight counts as the mean rows of the games the actor finished, with
`--expected-game-rows` (206 by default, the toy gate's mean) counted as `--games-per-proc`
earlier games, so the short games that end first do not let the actor fill every slot. The
learner drops an episode older than `ppo.max_lag` updates, so without the limit an
actor faster than the learner writes shards that are dropped unread. Set the limit to at least
`ppo.update_batch` divided by the number of actors, or the learner waits for rows no actor
writes. The `LearnerBacklogShards`, `LearnerBacklogRows` and `ThrottledSeconds` metrics report
it, and the actor logs a warning each metrics window that the throttle holds games back.

A recorded seat's reward is on its last row. `--speed-bonus` and `--life-bonus` (both 0 by
default) move part of a win's reward to how early the winner won and to its life lead
(`src/reward.rs`). The loser gets the negative, and a draw or a game at the turn cap gets 0.
Evaluation and the ladder read the game's result, not this reward.

With `--scenario-share <p>` a self-play actor starts a game from a scripted position with
probability `p` (`scenarios/README.md`). `GamesPerSecond` and `DecisionsPerSecond` count those
games and the decisions made after their takeover. `TimeoutRate` is over the games that start
at their first decision. `LineScenarioGames` and `RecipeScenarioGames` count the scenario games
of each kind.

A remote-policy actor plays the latest checkpoint the inference service serves, which it reads
from the service every 30 seconds, and reads only `past_pool.json` from the store. The learner
writes `latest.json` once a checkpoint passes parity on the CPU, and the service checks it again
on the GPU. When the service rejects one, it keeps serving the one before, reports
`LatestCheckpointRejected` as 1 and logs an error each minute until `latest.json` names another.
A service whose latest checkpoint fails at start serves the newest earlier checkpoint that
passes. The service exits when its `latest.json` watcher or metrics reporter stops.

On SIGTERM, SIGINT or a Spot notice (IMDSv2, polled every 5 seconds) the actor starts no new
game, plays the games in flight for up to `--drain-seconds` (45 by default), drops the ones still
running, and flushes the open shard.

## Fixtures

- `fixtures/parity/v3/golden.arrow`: 128 golden rows, written by
  `mtg-bot golden --rows 128 --out bots/bot/fixtures/parity/v3/golden.arrow`.
- `fixtures/parity/fixture-u00000001/`: a random-weight PolicyNet (d_model 16) exported by the
  learner, with its PyTorch outputs on those rows, and `policy_perturbed.onnx` with one
  value-head bias raised by 1e-2. `scripts/make_parity_fixture.py` writes it.

Regenerate both after a contract change that bumps `encoder_version`.
