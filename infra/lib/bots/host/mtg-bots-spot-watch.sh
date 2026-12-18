#!/bin/bash
# EC2 posts the Spot interruption notice 2 minutes before it stops the instance. On the notice
# this stops every workload, which gives each container SIGTERM and @@STOP_SECONDS@@ seconds to
# flush its open shard or save a checkpoint. It then pushes the checkpoints to S3 on hosts that
# keep them.
set -uo pipefail

imds_url=http://169.254.169.254/latest

while true; do
	if token="$(curl -sSf -X PUT -H 'X-aws-ec2-metadata-token-ttl-seconds: 60' "$imds_url/api/token")"; then
		code="$(curl -s -o /dev/null -w '%{http_code}' -H "X-aws-ec2-metadata-token: $token" "$imds_url/meta-data/spot/instance-action")"
		if [[ "$code" == 200 ]]; then
			echo "Spot interruption notice received. Stopping workloads."
			systemctl stop 'mtg-bots-actor@*.service' mtg-bots-learner.service mtg-bots-infer.service
			if [[ -x /usr/local/bin/mtg-bots-checkpoint-sync ]]; then
				/usr/local/bin/mtg-bots-checkpoint-sync push
			fi
			exit 0
		fi
	fi
	sleep @@SPOT_POLL_SECONDS@@
done
