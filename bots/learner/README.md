# Learner

The PyTorch learner for Experiment 1: behavior cloning, decoupled PPO with V-trace, checkpoints
and ONNX export. It reads trajectory shards through `mtg_contract` and never re-encodes a game.

## Commands

From `bots/learner`, with `uv sync --extra cpu` on a CPU host or `uv sync --extra cuda` on the
GPU host (PyTorch 2.16 CUDA 13.2 wheels):

| Command | What it does |
|---|---|
| `uv run mtg-learner bc --run-id <id> --idle-seconds 900` | One pass of behavior cloning over the run's `bc` shards. Stops when no shard arrives for the idle time or at `--target-games`, then tags `bc-final`. |
| `uv run mtg-learner ppo --run-id <id> --init-from <checkpoint dir>` | Decoupled PPO on `selfplay` and `probe` shards. Without `--init-from` it starts from random weights. |
| `uv run mtg-learner bench --instance g6.2xlarge --shards <dir>` | The Step 2 learner benchmark. Writes `bench/<yyyy-MM-dd>/<instance>.json`. |
| `uv run mtg-learner smoke --work-dir <dir> [--tiny]` | The CPU smoke run on a toy task, with an onnxruntime actor in the loop. Writes `smoke-report.json`. |

Training flags: `--data-dir` (default `$MTG_BOTS_DATA_DIR`), `--run-id` (default
`$MTG_BOTS_RUN_ID`), `--shards` (a directory or `s3://bucket/prefix/`; by default the run's prefix
in `$MTG_BOTS_BUCKET`, else `runs/<run-id>/shards/`), `--device`, `--bf16/--no-bf16` (default on
for CUDA), `--compile`, `--parity-binary <mtg-bot>`, `--set section.key=<json>` for a new run's
config, `--idle-seconds`, `--target-games` and `--max-updates`. SIGTERM finishes the current
update and writes a full checkpoint.

While no new shard arrives, the learner logs a warning and emits `WaitingForShardsSeconds`,
`HeldShards` and `HeldRows` every minute. After a minute with no new shard it trains on the
shards it holds, even short of `ppo.update_batch`. When the lag limit dropped every episode in
them, it consumes them and publishes the checkpoint again at the same update, so throttled actors
see the new cursor and start games again.

Checks: `uv run ruff format --check .`, `uv run ruff check .`, `uv run mypy mtg_learner tests`
and `uv run pytest`.

## Run directory

```
runs/<run-id>/
  config.json                  pinned on the first start; a restart keeps it
  shards/yyyy/MM/dd/<actor-id>-<seq>.arrows
  checkpoints/
    <run-id>-u<00000000>/      policy.onnx, parity.arrow, cursor.json, manifest.json,
                               and state.pt when full
    tags/<tag>.json            bc-final, milestone-1M, milestone-2M
    past_pool.json             {"checkpoints": [...]}, one entry per 100k games
    resume.json                newest full checkpoint
    latest.json                newest published policy, written last
```

`latest.json` and each tag file hold `{"checkpoint_id": ..., "policy_version": ...}`. A
checkpoint is published only when every parity gate passes. The learner publishes a policy after
every update, because an episode more than 8 updates behind is dropped, and writes a full
checkpoint (with `state.pt` and the optimizer) every 15 minutes, at each milestone and past-pool
entry, and on stop. It keeps the newest 16 policy-only checkpoints and the ones a pointer names.

`parity.arrow` is an Arrow IPC stream with the `schema.json` parity schema: the observation
columns of the checkpoint's sample rows, the PyTorch `logits` of each row's real candidates and
the PyTorch `expected_value`. `mtg-bot infer` checks the network against it before it serves the
checkpoint. A new PPO run's update 0 has no data yet, so its rows are the placeholder
observations of `placeholder.py`.

## Modules

| Module | Contents |
|---|---|
| `model.py` | `PolicyNet`: the entity transformer, `embed_card` over the id embedding and the feature table it trained with, the candidate scorer and the value head |
| `layout.py` | How each `schema.json` categorical slot is embedded |
| `distributions.py` | Masked log-softmax and entropy as `encoder.md` defines them |
| `vtrace.py` | V-trace(lambda) targets and advantages over whole episodes |
| `ppo.py`, `update.py` | The decoupled PPO loss and one update |
| `bc.py` | The cloning loss and one pass |
| `loop.py` | Both stages: collect whole shards, train, publish, checkpoint, resume |
| `data.py`, `shards.py`, `s3_store.py`, `cursor.py` | Listing, reading, rejecting and tracking shards |
| `checkpoint.py`, `export.py`, `parity.py` | The checkpoint directory, ONNX export, parity gates |
| `parity_file.py`, `placeholder.py` | `parity.arrow`, and the sample rows of update 0 |
| `bench.py`, `smoke.py`, `toy.py`, `synthetic.py` | Benchmark, smoke run, toy task, random batches |
