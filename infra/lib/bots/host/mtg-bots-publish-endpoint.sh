#!/bin/bash
# Writes this host's inference address to @@INFER_PARAMETER@@, where actors read it.
set -euo pipefail

imds_url=http://169.254.169.254/latest
token="$(curl -sSf -X PUT -H 'X-aws-ec2-metadata-token-ttl-seconds: 60' "$imds_url/api/token")"
private_ip="$(curl -sSf -H "X-aws-ec2-metadata-token: $token" "$imds_url/meta-data/local-ipv4")"
aws ssm put-parameter --region @@REGION@@ --name @@INFER_PARAMETER@@ --overwrite \
	--type String --value "$private_ip:@@INFER_PORT@@" >/dev/null
