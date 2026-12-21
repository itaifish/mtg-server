import { AutoScalingClient, paginateDescribeAutoScalingGroups } from '@aws-sdk/client-auto-scaling';
import { EC2Client } from '@aws-sdk/client-ec2';
import { Ec2NatGatewayApi } from './ec2-nat-api';
import { LAMBDA_ENV, requiredEnv } from './environment';
import { reapIdleNat } from './nat-teardown';

const autoscaling = new AutoScalingClient({});
const ec2 = new EC2Client({});

/**
 * Deletes a NAT gateway that `run.py` left behind, and releases idle project Elastic IPs. It
 * runs on a schedule, so a NAT gateway outlives a dead `run.py` by at most the grace period plus
 * one schedule interval.
 */
export async function handler(): Promise<void> {
	const tagKey = requiredEnv(LAMBDA_ENV.projectTagKey);
	const tagValue = requiredEnv(LAMBDA_ENV.projectTagValue);
	const api = new Ec2NatGatewayApi(
		ec2,
		{ key: tagKey, value: tagValue },
		requiredEnv(LAMBDA_ENV.allocatedAtTagKey),
	);
	const result = await reapIdleNat(api, {
		routeTableId: requiredEnv(LAMBDA_ENV.privateRouteTableId),
		fleetAtZero: await fleetAtZero(tagKey, tagValue),
		now: new Date(),
		reapAfterMinutes: Number(requiredEnv(LAMBDA_ENV.reapAfterMinutes)),
	});
	console.log(JSON.stringify({ message: 'NAT reaper ran', ...result }));
}

async function fleetAtZero(tagKey: string, tagValue: string): Promise<boolean> {
	const pages = paginateDescribeAutoScalingGroups(
		{ client: autoscaling },
		{ Filters: [{ Name: `tag:${tagKey}`, Values: [tagValue] }] },
	);
	for await (const page of pages) {
		if ((page.AutoScalingGroups ?? []).some((group) => (group.DesiredCapacity ?? 0) > 0)) {
			return false;
		}
	}
	return true;
}
