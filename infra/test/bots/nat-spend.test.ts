import {
	BYTES_PER_GB,
	MeteredNatGateway,
	natGatewayUsd,
	PUBLIC_IPV4_USD_PER_HOUR,
} from '../../lib/bots/lambda/nat-spend';

const T0 = new Date('2026-12-21T12:00:00Z');
const HOUR_MS = 3_600_000;
const at = (hours: number) => new Date(T0.getTime() + hours * HOUR_MS);
const PRICES = { usdPerHour: 0.045, usdPerGb: 0.045 };
const HOURLY = PRICES.usdPerHour + PUBLIC_IPV4_USD_PER_HOUR;

const gateway = (fields: Partial<MeteredNatGateway>): MeteredNatGateway => ({
	createTime: at(0),
	deleteTime: undefined,
	processedBytes: 0,
	...fields,
});

describe('natGatewayUsd', () => {
	it('charges from creation on the first meter run', () => {
		expect(natGatewayUsd([gateway({})], PRICES, null, at(2))).toBeCloseTo(2 * HOURLY);
	});

	it('charges only the hours since the last meter run', () => {
		expect(natGatewayUsd([gateway({})], PRICES, at(1), at(1.25))).toBeCloseTo(0.25 * HOURLY);
	});

	it('stops charging hours at deletion', () => {
		const deleted = gateway({ deleteTime: at(1.5) });

		expect(natGatewayUsd([deleted], PRICES, at(1), at(2))).toBeCloseTo(0.5 * HOURLY);
		expect(natGatewayUsd([deleted], PRICES, at(2), at(3))).toBe(0);
	});

	it('adds the processed bytes at the per-GB price', () => {
		const busy = gateway({ processedBytes: 3 * BYTES_PER_GB });

		expect(natGatewayUsd([busy], PRICES, at(1), at(1))).toBeCloseTo(3 * PRICES.usdPerGb);
	});
});
