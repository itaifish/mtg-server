#!/bin/bash
# Usage: mtg-bots-checkpoint-sync <push|restore>
# push copies the learner's local checkpoints and the run's config.json to S3 every
# @@CHECKPOINT_SYNC_SECONDS@@ seconds. Actors read latest.json, past_pool.json and the latest
# cursor.json from S3. The learner drops episodes more than `ppo.max_lag` (8) updates behind it,
# and a PPO update takes under a minute, so these files must reach S3 within seconds of each
# update. The learner writes a full checkpoint every 15 minutes, so a Spot interruption loses at
# most 15 minutes of training.
# S3 keeps every checkpoint, and the disk keeps a working set. The learner deletes a checkpoint
# from the disk once S3 lists all of its files (bots/learner/mtg_learner/retention.py). The
# inference service fetches a checkpoint from S3 when the disk no longer holds it.
# restore runs before the learner starts. It copies the pointer files, the past pool and the
# tags, then the checkpoint that resume.json names, which the learner resumes from, and the one
# that latest.json names, which the inference service serves first. It also copies each
# checkpoint that the run's `restore` list names from another run into this run's checkpoint
# directory. The learner warm-starts from it there, and the inference service can serve it as a
# frozen opponent.
set -euo pipefail

# The uid and gid that every mtg-bots image runs as (bots/docker/*.Dockerfile).
container_uid=10001
# The pointer files that each name one checkpoint directory.
pointers=(latest.json resume.json)
# The files restore copies besides the checkpoint directories.
restored_files=("${pointers[@]}" past_pool.json 'tags/*')

run_json="$(aws ssm get-parameter --region @@REGION@@ --name @@RUN_PARAMETER@@ --query Parameter.Value --output text)"
run_id="$(jq -r .run_id <<<"$run_json")"
if [[ "$run_id" == none ]]; then
	exit 0
fi
run_dir="@@DATA_DIR@@/runs/$run_id"
local_dir="$run_dir/checkpoints"
remote="s3://@@BUCKET@@/runs/$run_id/checkpoints"
# The learner pins the run's settings here, so a replacement host must not start the run afresh.
local_config="$run_dir/config.json"
remote_config="s3://@@BUCKET@@/runs/$run_id/config.json"

case "$1" in
push)
	if [[ ! -d "$local_dir" ]]; then
		exit 0
	fi
	# Each pointer names a complete checkpoint. The copies taken here before the sync can only
	# name a checkpoint whose files were complete when the sync started, so S3 never holds a
	# pointer to a checkpoint still being uploaded.
	staged="$(mktemp -d)"
	trap 'rm -rf "$staged"' EXIT
	excludes=()
	for pointer in "${pointers[@]}"; do
		excludes+=(--exclude "$pointer")
		if [[ -f "$local_dir/$pointer" ]]; then
			cp "$local_dir/$pointer" "$staged/$pointer"
		fi
	done
	# The learner stages a checkpoint in a directory whose name starts with a dot, writes pointer
	# files under a .tmp name before renaming them, and renames a directory it replaces to
	# <id>.orphan-<time>. None of these may reach S3, where restore would bring them back.
	aws s3 sync "$local_dir" "$remote" "${excludes[@]}" --exclude '.*' --exclude '*.tmp' \
		--exclude '*.orphan-*' --only-show-errors
	for pointer in "${pointers[@]}"; do
		if [[ -s "$staged/$pointer" ]]; then
			aws s3 cp "$staged/$pointer" "$remote/$pointer" --only-show-errors
		fi
	done
	if [[ -f "$local_config" ]]; then
		aws s3 cp "$local_config" "$remote_config" --only-show-errors
	fi
	;;
restore)
	mkdir -p "$local_dir"
	includes=()
	for file in "${restored_files[@]}"; do
		includes+=(--include "$file")
	done
	aws s3 sync "$remote" "$local_dir" --exclude '*' "${includes[@]}" --only-show-errors
	for pointer in "${pointers[@]}"; do
		if [[ -f "$local_dir/$pointer" ]]; then
			jq -r .checkpoint_id "$local_dir/$pointer"
		fi
	done | sort -u | while read -r checkpoint_id; do
		aws s3 sync "$remote/$checkpoint_id" "$local_dir/$checkpoint_id" --only-show-errors
	done
	# A run that has not started has no config.json in S3, and `aws s3 cp` fails on a missing key.
	if aws s3 ls "$remote_config" >/dev/null; then
		aws s3 cp "$remote_config" "$local_config" --only-show-errors
	fi
	jq -r '.restore // [] | .[] | "\(.run_id) \(.checkpoint_id)"' <<<"$run_json" |
		while read -r source_run checkpoint_id; do
			aws s3 sync "s3://@@BUCKET@@/runs/$source_run/checkpoints/$checkpoint_id" \
				"$local_dir/$checkpoint_id" --only-show-errors
		done
	chown -R "$container_uid:$container_uid" "@@DATA_DIR@@/runs/$run_id"
	;;
*)
	echo "Unknown mode $1. Expected push or restore." >&2
	exit 2
	;;
esac
