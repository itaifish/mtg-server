import {
	AutoScalingClient,
	paginateDescribeAutoScalingGroups,
	UpdateAutoScalingGroupCommand,
} from '@aws-sdk/client-auto-scaling';
import { LAMBDA_ENV, requiredEnv } from './environment';

const client = new AutoScalingClient({});

/**
 * Sets every Auto Scaling group tagged with the project tag to zero instances. The $200 budget
 * notification and the $190 estimated-spend alarm both invoke it.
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
}
