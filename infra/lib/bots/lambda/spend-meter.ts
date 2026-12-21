import { CloudWatchClient, PutMetricDataCommand, StandardUnit } from '@aws-sdk/client-cloudwatch';
import {
	_InstanceType,
	DescribeSpotPriceHistoryCommand,
	EC2Client,
	Instance,
	paginateDescribeInstances,
} from '@aws-sdk/client-ec2';
import {
	GetParameterCommand,
	ParameterType,
	PutParameterCommand,
	SSMClient,
} from '@aws-sdk/client-ssm';
import { Ec2NatGatewayApi } from './ec2-nat-api';
import { LAMBDA_ENV, requiredEnv } from './environment';
import { natSpendUsd } from './nat-meter';
import {
	accumulate,
	estimatedSpendUsd,
	onDemandPrice,
	parseSpendState,
	RunningInstance,
} from './spend-accumulator';

const ec2 = new EC2Client({});
const ssm = new SSMClient({});
const cloudwatch = new CloudWatchClient({});

/** States in which EC2 bills the instance-hour. */
const BILLED_STATES = ['pending', 'running', 'stopping', 'shutting-down'];
const SPOT_LIFECYCLE = 'spot';
const LINUX_PRODUCT = 'Linux/UNIX';
/** Lambda sets this variable to the Region the function runs in. */
const AWS_REGION_ENV = 'AWS_REGION';

/**
 * Adds the instance-hours of every project-tagged instance since the last run, priced at the
 * current Spot price, and the run NAT gateway's hours and processed bytes, and publishes the running total plus the fixed daily cost as a metric.
 */
export async function handler(): Promise<void> {
	const now = new Date();
	const stateParameter = requiredEnv(LAMBDA_ENV.stateParameter);
	const stored = await ssm.send(new GetParameterCommand({ Name: stateParameter }));
	const state = parseSpendState(stored.Parameter?.Value);

	const instances = await billedInstances(
		requiredEnv(LAMBDA_ENV.projectTagKey),
		requiredEnv(LAMBDA_ENV.projectTagValue),
	);
	const spotPrices = await currentSpotPrices(instances, now);
	const natUsd = await natSpendUsd(
		new Ec2NatGatewayApi(
			ec2,
			{
				key: requiredEnv(LAMBDA_ENV.projectTagKey),
				value: requiredEnv(LAMBDA_ENV.projectTagValue),
			},
			requiredEnv(LAMBDA_ENV.allocatedAtTagKey),
		),
		cloudwatch,
		requiredEnv(AWS_REGION_ENV),
		state.lastTickAt === null ? null : new Date(state.lastTickAt),
		now,
	);
	const instancesOnly = accumulate(
		state,
		instances,
		(instance) =>
			instance.lifecycle === SPOT_LIFECYCLE
				? spotPriceOf(spotPrices, instance)
				: onDemandPrice(instance.instanceType),
		now,
	);
	const next = { ...instancesOnly, computeUsd: instancesOnly.computeUsd + natUsd };
	const spendUsd = estimatedSpendUsd(next, now);

	await ssm.send(
		new PutParameterCommand({
			Name: stateParameter,
			Value: JSON.stringify(next),
			Type: ParameterType.STRING,
			Overwrite: true,
		}),
	);
	await cloudwatch.send(
		new PutMetricDataCommand({
			Namespace: requiredEnv(LAMBDA_ENV.metricNamespace),
			MetricData: [
				{
					MetricName: requiredEnv(LAMBDA_ENV.metricName),
					Value: spendUsd,
					Unit: StandardUnit.None,
					Timestamp: now,
				},
			],
		}),
	);
	console.log(JSON.stringify({ instances: instances.length, spendUsd, state: next }));
}

async function billedInstances(tagKey: string, tagValue: string): Promise<RunningInstance[]> {
	const pages = paginateDescribeInstances(
		{ client: ec2 },
		{
			Filters: [
				{ Name: `tag:${tagKey}`, Values: [tagValue] },
				{ Name: 'instance-state-name', Values: BILLED_STATES },
			],
		},
	);
	const instances: RunningInstance[] = [];
	for await (const page of pages) {
		for (const reservation of page.Reservations ?? []) {
			for (const instance of reservation.Instances ?? []) {
				instances.push(toRunningInstance(instance));
			}
		}
	}
	return instances;
}

function toRunningInstance(instance: Instance): RunningInstance {
	const { InstanceType, Placement, LaunchTime, InstanceId } = instance;
	if (InstanceType === undefined || Placement?.AvailabilityZone === undefined || !LaunchTime) {
		throw new Error(`Instance ${InstanceId} has no type, zone or launch time.`);
	}
	return {
		instanceType: InstanceType,
		availabilityZone: Placement.AvailabilityZone,
		lifecycle: instance.InstanceLifecycle === SPOT_LIFECYCLE ? 'spot' : 'on-demand',
		launchTime: LaunchTime,
	};
}

function priceKey(instanceType: string, availabilityZone: string): string {
	return `${instanceType}/${availabilityZone}`;
}

/** Asking for the history with start and end both at now returns the price in effect now. */
async function currentSpotPrices(
	instances: readonly RunningInstance[],
	now: Date,
): Promise<Map<string, number>> {
	const prices = new Map<string, number>();
	const spot = instances.filter((instance) => instance.lifecycle === SPOT_LIFECYCLE);
	for (const instance of spot) {
		const key = priceKey(instance.instanceType, instance.availabilityZone);
		if (prices.has(key)) {
			continue;
		}
		const history = await ec2.send(
			new DescribeSpotPriceHistoryCommand({
				InstanceTypes: [instance.instanceType as _InstanceType],
				AvailabilityZone: instance.availabilityZone,
				ProductDescriptions: [LINUX_PRODUCT],
				StartTime: now,
				EndTime: now,
			}),
		);
		const price = Number(history.SpotPriceHistory?.[0]?.SpotPrice);
		if (!Number.isFinite(price)) {
			throw new Error(`No Spot price for ${key}.`);
		}
		prices.set(key, price);
	}
	return prices;
}

function spotPriceOf(prices: ReadonlyMap<string, number>, instance: RunningInstance): number {
	const key = priceKey(instance.instanceType, instance.availabilityZone);
	const price = prices.get(key);
	if (price === undefined) {
		throw new Error(`No Spot price was fetched for ${key}.`);
	}
	return price;
}
