# Experiment 1 run control

`run.py` starts, watches, advances and stops the Experiment 1 steps (spec section 2) against the
`MtgBotsExperiment1` stack in `990343867959/us-east-2`. `u.py` computes `U` and writes `u.json`
for the kill-rule report. Both run on the operator's machine, from this directory, with the
`mtg-admin` profile (`EXPERIMENT-1-DEPLOY.md`, step 0).

```bash
uv sync
uv run run.py plan
```

## What run.py does

| Command | Effect |
|---|---|
| `plan` | Prints every step with its expected cost, cumulative cap and wall time. |
| `status` | Prints the run parameter, the inference endpoint, each group, the spend meter, the active step and the learner's accepted games. |
| `start <step> --image-tag <commit> [--yes] [--probe <name>] [--expected-cost <usd>]` | Starts one step. |
| `watch` | Polls every 5 minutes. Finishes the active step when the learner reaches its target, and stops everything when the spend meter reaches the step's cap. |
| `finish` | Writes the step's `usage.json`, records its spend in `spend.json`, scales its groups to 0 and idles the run. |
| `advance --image-tag <commit> [--yes]` | `finish`, then `start` of the next step, or of the next probe within 6a. |
| `stop` | Sets every group to 0, then idles the run, then waits for the instances to terminate, then deletes the NAT gateway and releases its Elastic IP. |

Before a step that runs on AWS, `start`:

1. prints the expected cost, wall time and cumulative cap;
2. refuses while another step is active or any group has a desired count above 0;
3. reads `MtgBots/EstimatedSpend` over the last 45 minutes, and refuses when it has no
   datapoint;
4. refuses when spend plus the expected cost passes the step's cumulative cap (the caps come from
   `mtg_eval.report.kill_rules.STEP_CAPS`; each is below the $200 hard stop);
5. refuses without `--yes` when the step launches instances.

Ctrl-C, SIGTERM or a timed-out wait during `start`, `watch`, `finish` or `advance` runs `stop`.
A shell starts a background job with SIGINT ignored, so stop a backgrounded `run.py` with
`kill <pid>`.

`--dry-run` prints every AWS call. It runs the reads and skips the writes, and the groups it would
scale report healthy at once, so the dry run reaches the end of the step. `--dry-run --offline`
also serves the reads from a stack at rest (`--assume-spend` sets the meter), so it needs no
credentials. A dry run writes nothing to the state directory either.

The state directory (default `~/.mtg-bots/exp1`, `--state-dir` to change) holds:

| Path | Contents |
|---|---|
| `active.json` | The running step and when it started |
| `spend.json` | FORMATS.md `spend.json`, one entry per finished step |
| `steps/<step>/usage.json` | Instance-hours and prices when the step finished; `steps/6a-<probe>/` for each probe |
| `bench/<yyyy-MM-dd>/*.json` | The Step 2 benchmark files |

## The NAT gateway

The account keeps VPC Block Public Access on in us-east-2 in `block-ingress` mode, which drops
internet gateway traffic for an instance with a public address. The hosts run in the stack's
private subnet and reach ECR, SSM, CloudWatch and the NVIDIA package repository through a NAT
gateway in the public subnet. S3 traffic goes through the S3 gateway endpoint.

The gateway costs $0.045 an hour plus $0.045 per GB, so it exists only for a run. A step that
launches hosts creates it (or reuses a live one), waits until it is available and points the
private subnet's `0.0.0.0/0` route at it, all before it scales a group. `finish` and `stop`
remove the route, delete the gateway and release its Elastic IP after the groups have
terminated their instances. Two Lambda functions in the stack cover a `run.py` that dies first:

- the kill switch deletes the gateway when it sets the groups to 0;
- the NAT reaper runs every 15 minutes, deletes a gateway older than 30 minutes while every
  group is at 0, and releases idle project Elastic IPs.

The spend meter adds the gateway's hours and processed bytes at the Price List API prices.
`status` lists the live gateways.

## Steps

| Step | run.py | Groups (gpu, bench-l40s, actors) | Expected | Cap |
|---|---|---|---:|---:|
| 0 | prints that it runs on the Cloud Desktop | 0, 0, 0 | $0 | $0 |
| 1 | checks that the three images carry the tag, and lists the groups | 0, 0, 0 | $0.50 | $5 |
| 2 | benchmarks over Run Command, saves the output, finishes | 1, 1, 1 | $3 | $15 |
| 3 | `exp1-bc`: `mtg-learner bc --target-games 1000000`, purposeful actors | 1, 0, 2 | $21.00 | $35 |
| 4 | `exp1-ppo`: `ppo --init-from <bc-final> --target-games 1000000`, remote actors | 1, 0, 2 | $7.80 | $60 |
| 5 | `exp1-ppo`: `ppo --target-games 2000000`, resumed from the run's `latest.json` | 1, 0, 2 | $7.80 | $90 |
| 6a | `exp1-probe-<name>`: one probe per start, 200k games, warm-started from the milestone and playing against it | 1, 0, 2 | $1.45 each, $11.60 total | $130 |
| 6b | prints that it runs on the Cloud Desktop | 0, 0, 0 | $0 | $130 |
| 7 | `stop` | 0, 0, 0 | $0 | $130 |

A warm start reads the tag pointer from `runs/<run>/checkpoints/tags/<tag>.json` in S3 and lists
the checkpoint under `restore` in the run parameter. The GPU host copies it into the new run's
checkpoint directory before the learner starts (`mtg-bots-checkpoint-sync restore`).

Probes, in `advance` order: `storm-1m`, `goryos-1m`, `storm-mirror-1m`, `goryos-mirror-1m`,
`storm-2m`, `goryos-2m`, `storm-mirror-2m`, `goryos-mirror-2m`. If the projection before Step 3
passes $200, the spec drops the 1M probes first: start `6a --probe storm-2m` and advance from
there.

## Step 2 and U

Step 2 keeps the run parameter idle, scales one host per group and sends each host a Run Command
script (`mtg_ops/bench_scripts.py`):

- The c8g.4xlarge host runs `mtg-bot bench-env --seconds 450 --threads 16`, 450 seconds on each
  of the four seat-cells.
- Each GPU host plays 2,000 purposeful games into local shards with the x86 `mtg-bot` from the
  learner image and runs `mtg-learner bench` on those shards. It then clones the same games with
  `mtg-learner bc` to get a checkpoint, and runs `mtg-bot bench-infer` on that checkpoint at batch
  64, 256 and 1,024.

Run Command keeps only the first 24,000 characters of a command's output and the first 8,000 of
its errors. Each script therefore writes the full output of its benchmarks to
`<instance type>-bench.log` on the host, uploads the log and its result files to
`s3://mtg-bots-990343867959-us-east-2/bench/exp1-bench/<date>/<instance type>/`, and prints the
last 7,000 bytes of the log as its errors. `run.py` downloads every file under that prefix into
`bench/<date>/`.

Run Command can reach a host before cloud-init has started Docker. Each script therefore first
waits for `cloud-init status --wait` and then until `docker info` answers. After 600 seconds
it exits 1 with a message that names the step it was waiting for.

A `bench-env` thread stops at its deadline, in the middle of a game if it has to, and counts
only the games that ended before it. The actor script then takes four cells of 450 seconds plus
the host wait and the image pull, inside its 3,600-second Run Command limit.

The learner bench measures every batch with `torch.compile` off first; those cases must pass.
It then measures with `torch.compile` on, and a case that fails to compile goes into the file's
`failures` with its full traceback. `u.py` takes `T` from the rows with `torch.compile` off,
since training runs without it.

The GPU group can launch any type in its list (`g6.2xlarge`, `g5.2xlarge`, `g6.4xlarge`,
`g5.4xlarge`), and the L40S group `g6e.xlarge` or `g6e.2xlarge`. `run.py` names each file after
the type the host launched as and adds that type to the file as `instance_type`. `u.py` prices
the GPU at the type the learner and inference files name, and refuses two files from different
types.

```bash
day=2026-12-20   # the Step 2 date
gpu=g6.2xlarge   # the type in the saved GPU file names
uv run u.py \
  --learner-bench ~/.mtg-bots/exp1/bench/$day/$gpu-learner.json \
  --infer-bench ~/.mtg-bots/exp1/bench/$day/$gpu-infer.json \
  --actor-bench ~/.mtg-bots/exp1/bench/$day/c8g.4xlarge-env.json \
  --usage ~/.mtg-bots/exp1/steps/2/usage.json \
  --out ~/.mtg-bots/exp1/bench/$day/u.json
```

`u.py` prints `U` and compares it with K1 ($42). With `--shards <dir>` in place of
`--actor-bench` (shards downloaded from a training step, with that step's `usage.json`) it counts
games and decisions in the shards, divides by the actor instance-hours, and also prints the
observed cost: every instance-hour in the usage at its price, over the games counted.

## What the binaries must accept

`run.py` passes these flags, and `mtg-bots-container` adds `--run-id` and the `MTG_BOTS_*`
variables on the hosts.

| Command | Flags | Output |
|---|---|---|
| `mtg-bot bench-env` | `--seconds` (per seat-cell), `--threads`, `--out <file>` | `{"bot", "g_core", "d", "cells": [{"cell", "threads", "seconds", "games", "decisions_per_seat": [play, draw]}]}`; other keys are ignored |
| `mtg-bot bench-infer` | `--checkpoint <dir>`, `--device cuda`, `--batch` (repeated), `--seconds` (per batch), `--out <file>` | `{"rows": [{"batch", "decisions_per_second", "p50_ms", "p99_ms"}]}` |
| `mtg-bot actor` | `--run-id`, `--actor-id`, `--policy purposeful\|remote`, `--games-per-proc`, `--max-games`, `--data-dir`; for probes `--mode probe`, `--probe-deck`, `--cell <play>/<draw>` (repeated), `--probe-opponent checkpoint:<id>` | shards |
| `mtg-bot infer` | `--bind`, `--checkpoints` | |
| `mtg-learner bc\|ppo` | `--parity-binary`, `--target-games`, `--init-from` (ppo), `--data-dir`, `--idle-seconds` | checkpoints |
| `mtg-learner bench` | `--instance`, `--shards`, `--seconds`, `--compile-settings off on`, `--out-dir` | `bench/<date>/<instance>.json` with `rows` and `failures` |

## Checks

```bash
uv run ruff format --check . && uv run ruff check . && uv run mypy mtg_ops tests run.py u.py && uv run pytest
```
