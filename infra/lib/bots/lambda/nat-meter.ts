import {
	CloudWatchClient,
	GetMetricDataCommand,
	MetricDataQuery,
} from '@aws-sdk/client-cloudwatch';
import { NatGatewayApi, ProjectNatGateway } from './nat-teardown';
import { fetchNatPrices } from './nat-pricing';
import { MeteredNatGateway, meteredSince, natGatewayUsd } from './nat-spend';

const NAT_METRICS = {
	namespace: 'AWS/NATGateway',
	dimension: 'NatGatewayId',
	/** Bytes from the hosts plus bytes from the internet: every byte the gateway processes. */
	processed: ['BytesInFromSource', 'BytesInFromDestination'],
	statistic: 'Sum',
	periodSeconds: 60,
} as const;

/**
 * The NAT gateway cost since the last meter run: hours at the Price List API hourly price plus
 * the bytes CloudWatch reports at the per-GB price. With no gateway in the window it calls
 * neither API.
 */
export async function natSpendUsd(
	api: NatGatewayApi,
	cloudwatch: CloudWatchClient,
	region: string,
	lastTick: Date | null,
	now: Date,
): Promise<number> {
	const gateways = (await api.projectNatGateways()).filter(
		(gateway) =>
			gateway.deleteTime === undefined ||
			gateway.deleteTime > meteredSince(gateway.createTime, lastTick),
	);
	if (gateways.length === 0) {
		return 0;
	}
	const metered: MeteredNatGateway[] = [];
	for (const gateway of gateways) {
		metered.push({
			createTime: gateway.createTime,
			deleteTime: gateway.deleteTime,
			processedBytes: await processedBytes(cloudwatch, gateway, lastTick, now),
		});
	}
	return natGatewayUsd(metered, await fetchNatPrices(region), lastTick, now);
}

async function processedBytes(
	cloudwatch: CloudWatchClient,
	gateway: ProjectNatGateway,
	lastTick: Date | null,
	now: Date,
): Promise<number> {
	const queries: MetricDataQuery[] = NAT_METRICS.processed.map((metricName, index) => ({
		Id: `m${index}`,
		MetricStat: {
			Metric: {
				Namespace: NAT_METRICS.namespace,
				MetricName: metricName,
				Dimensions: [{ Name: NAT_METRICS.dimension, Value: gateway.id }],
			},
			Period: NAT_METRICS.periodSeconds,
			Stat: NAT_METRICS.statistic,
		},
	}));
	const response = await cloudwatch.send(
		new GetMetricDataCommand({
			MetricDataQueries: queries,
			StartTime: meteredSince(gateway.createTime, lastTick),
			EndTime: now,
		}),
	);
	return (response.MetricDataResults ?? [])
		.flatMap((result) => result.Values ?? [])
		.reduce((sum, value) => sum + value, 0);
}
