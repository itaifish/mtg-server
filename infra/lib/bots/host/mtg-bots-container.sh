#!/bin/bash
# Usage: mtg-bots-container <learner|infer|actor> [index]
# Starts one workload container for the run that run.py wrote to @@RUN_PARAMETER@@.
set -euo pipefail

# The uid and gid that every mtg-bots image runs as (bots/docker/*.Dockerfile).
container_uid=10001
# In Docker's default blocking mode, a container's write to stdout waits while the awslogs
# driver cannot send to CloudWatch Logs, so a CloudWatch Logs outage stops training. In
# non-blocking mode Docker holds up to this many bytes of log lines in memory and drops lines past
# it. The lines are logs and EMF metric records only. Checkpoints, shards and pointer files go to
# S3 and do not pass through the log.
log_buffer=16m

workload="$1"
index="${2:-0}"
imds_url=http://169.254.169.254/latest

run_json="$(aws ssm get-parameter --region @@REGION@@ --name @@RUN_PARAMETER@@ --query Parameter.Value --output text)"
run_id="$(jq -r .run_id <<<"$run_json")"
if [[ "$run_id" == none ]]; then
	echo "@@RUN_PARAMETER@@ holds no run, so $workload does not start."
	exit 0
fi
image_tag="$(jq -r .image_tag <<<"$run_json")"

# The containers run as a non-root user, so the data directory they write must belong to it.
install -d -o "$container_uid" -g "$container_uid" @@DATA_DIR@@

token="$(curl -sSf -X PUT -H 'X-aws-ec2-metadata-token-ttl-seconds: 300' "$imds_url/api/token")"
imds() { curl -sSf -H "X-aws-ec2-metadata-token: $token" "$imds_url/meta-data/$1"; }
instance_id="$(imds instance-id)"
private_ip="$(imds local-ipv4)"

aws ecr get-login-password --region @@REGION@@ |
	docker login --username AWS --password-stdin @@REGISTRY@@ >/dev/null

# Host networking lets the inference service bind the private IPv4 that the bots-gpu security
# group admits actors to. It also keeps IMDS one hop away, so the launch template keeps the
# default IMDSv2 hop limit of 1.
common=(
	--rm --name "mtg-bots-$workload-$index" --network host
	--log-driver awslogs
	--log-opt mode=non-blocking
	--log-opt "max-buffer-size=$log_buffer"
	--log-opt awslogs-region=@@REGION@@
	--log-opt "awslogs-group=@@LOG_GROUP_PREFIX@@/$workload"
	--log-opt "awslogs-stream=$instance_id-$index"
	-e AWS_REGION=@@REGION@@
	-e MTG_BOTS_BUCKET=@@BUCKET@@
	-e "MTG_BOTS_RUN_ID=$run_id"
	-e MTG_BOTS_DATA_DIR=@@DATA_DIR@@
	-v @@DATA_DIR@@:@@DATA_DIR@@
)

case "$workload" in
learner)
	mapfile -t args < <(jq -r '.learner_args[]' <<<"$run_json")
	exec docker run "${common[@]}" --gpus all "@@REGISTRY@@/@@REPO_LEARNER@@:$image_tag" "${args[@]}"
	;;
infer)
	mapfile -t args < <(jq -r '.infer_args[]' <<<"$run_json")
	exec docker run "${common[@]}" --gpus all "@@REGISTRY@@/@@REPO_GPU@@:$image_tag" \
		infer --bind "$private_ip" --port @@INFER_PORT@@ "${args[@]}"
	;;
actor)
	endpoint="$(aws ssm get-parameter --region @@REGION@@ --name @@INFER_PARAMETER@@ --query Parameter.Value --output text)"
	if [[ "$endpoint" == none ]]; then
		echo "@@INFER_PARAMETER@@ holds no inference endpoint yet. Systemd retries this unit."
		exit 1
	fi
	mapfile -t args < <(jq -r '.actor_args[]' <<<"$run_json")
	exec docker run "${common[@]}" \
		-e "MTG_BOTS_INFER_ENDPOINT=$endpoint" \
		-e "MTG_BOTS_ACTOR_ID=$instance_id-$index" \
		"@@REGISTRY@@/@@REPO_CPU@@:$image_tag" actor --run-id "$run_id" "${args[@]}"
	;;
*)
	echo "Unknown workload $workload. Expected learner, infer or actor." >&2
	exit 2
	;;
esac
