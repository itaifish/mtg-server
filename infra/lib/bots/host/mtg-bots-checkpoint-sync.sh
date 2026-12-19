#!/bin/bash
# Usage: mtg-bots-checkpoint-sync <push|restore>
# push copies the learner's local checkpoints to S3. restore copies them back before the learner
# starts on a replacement host, so a Spot interruption loses at most one 15-minute interval.
set -euo pipefail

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
	;;
*)
	echo "Unknown mode $1. Expected push or restore." >&2
	exit 2
	;;
esac
