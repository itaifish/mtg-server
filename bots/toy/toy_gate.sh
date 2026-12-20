#!/usr/bin/env bash
# The Experiment 1 toy gate on one CPU host, with no AWS: behavior cloning, PPO in self-play
# through a loopback inference service, evaluation, parity and the run.py dry runs.
#
#   bots/toy/toy_gate.sh [stage...]
#
# Stages, in order: build clone bc selfplay eval parity ops. Without arguments every stage runs.
# Each stage writes its logs and a check summary under $TOY_WORK/logs, and exits non-zero when a
# check fails. The sizes below are the smallest that exercise every path; raise them with the
# variables of the same name.
set -euo pipefail

repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
work="${TOY_WORK:-$HOME/.mtg-bots/toy}"
data="$work/data"
logs="$work/logs"
bot="$repo/target/release/mtg-bot"
learner_dir="$repo/bots/learner"
# The venv entry point, not `uv run`, so a SIGKILL reaches the learner itself.
learner_bin="$learner_dir/.venv/bin/mtg-learner"
toy_dir="$repo/bots/toy"

clone_actors="${CLONE_ACTORS:-16}"
clone_games_per_actor="${CLONE_GAMES_PER_ACTOR:-250}"
selfplay_actors="${SELFPLAY_ACTORS:-8}"
selfplay_games_in_flight="${SELFPLAY_GAMES_IN_FLIGHT:-32}"
selfplay_target_games="${SELFPLAY_TARGET_GAMES:-2000}"
# Updates before the learner and one actor are killed, to test resume.
kill_after_updates="${KILL_AFTER_UPDATES:-2}"
# Seconds after that update's record, so the kill lands inside the next collect or update.
kill_delay_seconds="${KILL_DELAY_SECONDS:-20}"
eval_bundles="${EVAL_BUNDLES:-50}"
ppo_update_batch="${PPO_UPDATE_BATCH:-8192}"
ppo_minibatch="${PPO_MINIBATCH:-1024}"
# Unread rows each self-play actor may have before it waits for the learner: two update batches
# across the actors, so episodes reach the learner well inside its lag limit and every paused
# actor still leaves a full update batch to read.
max_unread_rows="${MAX_UNREAD_ROWS:-$((2 * ppo_update_batch / selfplay_actors))}"
checkpoint_seconds="${CHECKPOINT_SECONDS:-60}"
idle_seconds="${IDLE_SECONDS:-60}"

clone_run=toy-bc
ppo_run=toy-ppo
eval_id=toy-final
loopback=127.0.0.1
infer_port=50051
infer_ready_seconds=120
poll_seconds=5
purposeful=bot:purposeful@1
random_bot=bot:random@1

mkdir -p "$data" "$logs"
export ORT_DYLIB_PATH="${ORT_DYLIB_PATH:-$("$repo/bots/bot/scripts/onnxruntime.sh" cpu)}"

note() { echo "$(date -u +%FT%TZ) $*" | tee -a "$logs/toy-gate.log"; }
now() { date -u +%s; }
learner() { "$learner_bin" "$@"; }
toy_check() { (cd "$toy_dir" && uv run mtg-toy check "$@"); }
checkpoints() { echo "$data/runs/$1/checkpoints"; }
pointer() { jq -r .checkpoint_id "$1"; }
updates_in() { jq -s 'map(select(.PolicyVersion != null)) | length' "$1"; }

wait_for_file() {
	local path=$1 limit=$2 waited=0
	while [[ ! -f "$path" ]]; do
		((waited >= limit)) && { note "no $path after $limit s"; return 1; }
		sleep "$poll_seconds"
		waited=$((waited + poll_seconds))
	done
}

stage_build() {
	(cd "$repo" && cargo build --release --locked -p mtg-bot)
	(cd "$learner_dir" && uv sync --extra cpu)
	(cd "$toy_dir" && uv sync)
}

stage_clone() {
	local started pids=()
	started=$(now)
	for i in $(seq -w 1 "$clone_actors"); do
		"$bot" actor --run-id "$clone_run" --actor-id "bc$i" --policy purposeful \
			--max-games "$clone_games_per_actor" --data-dir "$data" --no-imds --metrics-seconds 30 \
			>"$logs/bc-actor-$i.out" 2>"$logs/bc-actor-$i.err" &
		pids+=($!)
	done
	wait "${pids[@]}"
	note "clone: $((clone_actors * clone_games_per_actor)) games on $clone_actors processes in $(($(now) - started)) s"
	toy_check --actor-log "$logs"/bc-actor-*.out --shards "$data/runs/$clone_run/shards" \
		--out "$logs/clone-summary.json"
}

stage_bc() {
	local started
	started=$(now)
	learner bc --run-id "$clone_run" --data-dir "$data" --device cpu --idle-seconds "$idle_seconds" \
		--parity-binary "$bot" --set "checkpoint.interval_seconds=$checkpoint_seconds" \
		>"$logs/bc-learner.out" 2>"$logs/bc-learner.err"
	note "bc: $(($(now) - started)) s, bc-final $(pointer "$(checkpoints "$clone_run")/tags/bc-final.json")"
	toy_check --learner-log "$logs/bc-learner.out" --out "$logs/bc-summary.json"
}

# Starts the PPO learner in the background and sets `learner_pid`. A background job started
# inside `$(...)` belongs to that subshell, so these helpers set variables instead of printing.
start_ppo() {
	local log=$1 init=$2
	# The binary itself, not the `learner` function: a backgrounded function is a subshell, and
	# `$!` would then name the subshell rather than the learner that the kill must reach.
	"$learner_bin" ppo --run-id "$ppo_run" --data-dir "$data" --device cpu --init-from "$init" \
		--parity-binary "$bot" --target-games "$selfplay_target_games" --idle-seconds "$idle_seconds" \
		--set "ppo.update_batch=$ppo_update_batch" --set "ppo.minibatch=$ppo_minibatch" \
		--set "checkpoint.interval_seconds=$checkpoint_seconds" >"$log" 2>"${log%.out}.err" &
	learner_pid=$!
}

# Starts one remote actor in the background and appends its pid to `actors`.
start_actor() {
	local id=$1
	"$bot" actor --run-id "$ppo_run" --actor-id "$id" --policy remote \
		--endpoint "$loopback:$infer_port" --games-per-proc "$selfplay_games_in_flight" \
		--max-unread-rows "$max_unread_rows" \
		--data-dir "$data" --no-imds --metrics-seconds 30 >"$logs/sp-actor-$id.out" 2>"$logs/sp-actor-$id.err" &
	actors+=($!)
}

stage_selfplay() {
	local bc_final init infer started victim killed_learner
	learner_pid=""
	actors=()
	bc_final=$(pointer "$(checkpoints "$clone_run")/tags/bc-final.json")
	init="$(checkpoints "$clone_run")/$bc_final"
	started=$(now)
	start_ppo "$logs/ppo-learner-1.out" "$init"
	wait_for_file "$(checkpoints "$ppo_run")/latest.json" "$infer_ready_seconds"
	RUST_LOG=info "$bot" infer --bind "$loopback" --port "$infer_port" \
		--checkpoints "$(checkpoints "$ppo_run")" --device cpu \
		>"$logs/infer.out" 2>"$logs/infer.err" &
	infer=$!
	sleep "$poll_seconds"
	for i in $(seq -w 1 "$selfplay_actors"); do
		start_actor "sp$i"
	done
	while (($(updates_in "$logs/ppo-learner-1.out") < kill_after_updates)); do
		sleep "$poll_seconds"
	done
	sleep "$kill_delay_seconds"
	victim=${actors[0]}
	note "selfplay: killing the learner ($learner_pid) and the first actor ($victim) with SIGKILL"
	kill -KILL "$learner_pid" "$victim"
	wait "$learner_pid" "$victim" || true
	killed_learner=$learner_pid
	actors=("${actors[@]:1}")
	start_actor "sp-restarted"
	if kill -0 "$killed_learner" 2>/dev/null; then
		note "selfplay: the killed learner is still running"
		return 1
	fi
	start_ppo "$logs/ppo-learner-2.out" "$init"
	wait "$learner_pid"
	note "selfplay: learner reached $selfplay_target_games games in $(($(now) - started)) s," \
		"resumed from $(tail -n 1 "$logs/ppo-learner-2.out" | jq -r .resumed_from)"
	kill -TERM "${actors[@]}"
	wait "${actors[@]}" || true
	kill -TERM "$infer"
	wait "$infer" || true
	toy_check --actor-log "$logs"/sp-actor-*.out --learner-log "$logs"/ppo-learner-*.out \
		--shards "$data/runs/$ppo_run/shards" --out "$logs/selfplay-summary.json"
}

stage_eval() {
	local final dir="$work/eval/$eval_id"
	final="checkpoint:$(pointer "$(checkpoints "$ppo_run")/latest.json")"
	mkdir -p "$dir"
	jq -n --arg id "$eval_id" --arg pilot "$final" --arg purposeful "$purposeful" \
		--arg random "$random_bot" --argjson bundles "$eval_bundles" \
		--arg checkpoints "$(checkpoints "$ppo_run")" '{
			eval_id: $id, bundles: $bundles, checkpoints: $checkpoints, choice: "sample",
			pairings: [
				{play: $pilot, draw: $pilot},
				{play: $purposeful, draw: $pilot}, {play: $pilot, draw: $purposeful},
				{play: $random, draw: $pilot}, {play: $pilot, draw: $random}
			]}' >"$dir/manifest.json"
	"$bot" eval --manifest "$dir/manifest.json" >"$logs/eval.out" 2>"$logs/eval.err"
	jq -n --arg id "$eval_id" --arg pilot "$final" --arg baseline "$purposeful" \
		--arg anchor "$random_bot" '{
			eval_id: $id, pilot: $pilot, baseline: $baseline, results: ["results.parquet"],
			elo: {anchor: $anchor, resamples: 200}}' >"$dir/report-manifest.json"
	(cd "$repo/bots/eval" && uv run mtg-eval report --manifest "$dir/report-manifest.json" --out "$dir") \
		>"$logs/eval-report.out" 2>&1
	note "eval: $(jq -c '.' "$dir/report.json" | head -c 400)"
}

stage_parity() {
	local latest
	latest="$(checkpoints "$ppo_run")/$(pointer "$(checkpoints "$ppo_run")/latest.json")"
	"$bot" parity --checkpoint "$latest" --devices cpu >"$logs/parity.out" 2>&1
	note "parity: $(tail -n 1 "$logs/parity.out")"
}

stage_ops() {
	local ops="$repo/bots/ops" step
	(cd "$ops" && uv run run.py plan) >"$logs/ops-plan.out" 2>&1
	for step in 0 1 2 3 4 5 6a 6b 7; do
		local probe=()
		[[ "$step" == 6a ]] && probe=(--probe storm-1m)
		(cd "$ops" && uv run run.py --dry-run --offline start "$step" --image-tag toygate --yes \
			"${probe[@]}") >"$logs/ops-dry-run-$step.out" 2>&1 || true
	done
	note "ops: plan and dry runs written to $logs/ops-*.out"
}

stages=("$@")
((${#stages[@]})) || stages=(build clone bc selfplay eval parity ops)
for stage in "${stages[@]}"; do
	note "stage $stage"
	"stage_$stage"
done
