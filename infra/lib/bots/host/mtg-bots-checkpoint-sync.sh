#!/bin/bash
# Usage: mtg-bots-checkpoint-sync <push|restore>
# push copies the learner's local checkpoints to S3. restore copies them back before the learner
# starts on a replacement host, so a Spot interruption loses at most one 15-minute interval.
# restore also copies each checkpoint that the run's `restore` list names from another run into
# this run's checkpoint directory. The learner warm-starts from it there, and the inference
# service can serve it as a frozen opponent.
set -euo pipefail

# The uid and gid that every mtg-bots image runs as (bots/docker/*.Dockerfile).
container_uid=10001

run_json="$(aws ssm get-parameter --region @@REGION@@ --name @@RUN_PARAMETER@@ --query Parameter.Value --output text)"
run_id="$(jq -r .run_id <<<"$run_json")"
if [[ "$run_id" == none ]]; then
	exit 0
fi
local_dir="@@DATA_DIR@@/runs/$run_id/checkpoints"
remote="s3://@@BUCKET@@/runs/$run_id/checkpoints"

case "$1" in
push)
	if [[ ! -d "$local_dir" ]]; then
		exit 0
	fi
	# latest.json names the newest complete checkpoint. The copy taken here before the sync can
	# only name a checkpoint whose files were complete when the sync started, so S3 never holds a
	# latest.json that points at a checkpoint still being uploaded.
	latest="$(mktemp)"
	trap 'rm -f "$latest"' EXIT
	if [[ -f "$local_dir/latest.json" ]]; then
		cp "$local_dir/latest.json" "$latest"
	fi
	aws s3 sync "$local_dir" "$remote" --exclude latest.json --only-show-errors
	if [[ -s "$latest" ]]; then
		aws s3 cp "$latest" "$remote/latest.json" --only-show-errors
	fi
	;;
restore)
	mkdir -p "$local_dir"
	aws s3 sync "$remote" "$local_dir" --only-show-errors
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
