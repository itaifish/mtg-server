const MS_PER_HOUR = 3_600_000;

/** Counted as 10^9 bytes, which overstates the charge slightly if AWS counts 2^30. */
export const BYTES_PER_GB = 1e9;

/** The in-use public IPv4 price, which the NAT gateway's Elastic IP pays on top of the gateway. */
export const PUBLIC_IPV4_USD_PER_HOUR = 0.005;

export interface NatPrices {
	readonly usdPerHour: number;
	readonly usdPerGb: number;
}

export interface MeteredNatGateway {
	readonly createTime: Date;
	readonly deleteTime: Date | undefined;
	/** Bytes the gateway processed in both directions since the last meter run. */
	readonly processedBytes: number;
}

/**
 * The NAT gateway hours and data processing since the last meter run. A gateway bills from its
 * creation until its deletion, so the hours are clipped to that span.
 */
export function natGatewayUsd(
	gateways: readonly MeteredNatGateway[],
	prices: NatPrices,
	lastTick: Date | null,
	now: Date,
): number {
	return gateways.reduce((sum, gateway) => {
		const from = meteredSince(gateway.createTime, lastTick);
		const to =
			gateway.deleteTime !== undefined && gateway.deleteTime < now ? gateway.deleteTime : now;
		const hours = Math.max(0, to.getTime() - from.getTime()) / MS_PER_HOUR;
		const dataUsd = (gateway.processedBytes / BYTES_PER_GB) * prices.usdPerGb;
		return sum + hours * (prices.usdPerHour + PUBLIC_IPV4_USD_PER_HOUR) + dataUsd;
	}, 0);
}

/** The later of the last meter run and the gateway's creation. */
export function meteredSince(createTime: Date, lastTick: Date | null): Date {
	return lastTick !== null && lastTick > createTime ? lastTick : createTime;
}
