import {
	AutoScalingClient,
	paginateDescribeAutoScalingGroups,
	UpdateAutoScalingGroupCommand,
} from '@aws-sdk/client-auto-scaling';
import { EC2Client } from '@aws-sdk/client-ec2';
import { Ec2NatGatewayApi } from './ec2-nat-api';
import { LAMBDA_ENV, requiredEnv } from './environment';
import { tearDownNat } from './nat-teardown';

const client = new AutoScalingClient({});
const ec2 = new EC2Client({});

/**
 * Sets every Auto Scaling group tagged with the project tag to zero instances, then deletes the
 * run NAT gateway. The $500 budget notification and the $490 estimated-spend alarm both invoke
 * it. The NAT reaper releases the gateway's Elastic IP once EC2 has deleted the gateway.
 */
export async function handler(): Promise<void> {
	const tagKey = requiredEnv(LAMBDA_ENV.projectTagKey);
	const tagValue = requiredEnv(LAMBDA_ENV.projectTagValue);
	const pages = paginateDescribeAutoScalingGroups(
		{ client },
		{ Filters: [{ Name: `tag:${tagKey}`, Values: [tagValue] }] },
	);
	const stopped: string[] = [];
	for await (const page of pages) {
		for (const group of page.AutoScalingGroups ?? []) {
			const name = group.AutoScalingGroupName;
			if (name === undefined) {
				continue;
			}
			await client.send(
				new UpdateAutoScalingGroupCommand({
					AutoScalingGroupName: name,
					MinSize: 0,
					DesiredCapacity: 0,
				}),
			);
			stopped.push(name);
		}
	}
	console.log(JSON.stringify({ message: 'Set Auto Scaling groups to zero', groups: stopped }));

	const natGateways = await tearDownNat(
		new Ec2NatGatewayApi(
			ec2,
			{ key: tagKey, value: tagValue },
			requiredEnv(LAMBDA_ENV.allocatedAtTagKey),
		),
		requiredEnv(LAMBDA_ENV.privateRouteTableId),
	);
	console.log(JSON.stringify({ message: 'Deleted NAT gateways', natGateways }));
}
