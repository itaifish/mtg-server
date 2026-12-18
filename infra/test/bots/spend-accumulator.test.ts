import {
	accumulate,
	estimatedSpendUsd,
	FIXED_USD_PER_DAY,
	INITIAL_SPEND_STATE,
	onDemandPrice,
	parseSpendState,
	PRICE_MARGIN,
	RunningInstance,
	SpendState,
} from '../../lib/bots/lambda/spend-accumulator';

const T0 = new Date('2026-12-20T00:00:00Z');
const HOUR_MS = 3_600_000;
const at = (hours: number) => new Date(T0.getTime() + hours * HOUR_MS);

const SPOT_L4: RunningInstance = {
	instanceType: 'g6.2xlarge',
	availabilityZone: 'us-east-2a',
	lifecycle: 'spot',
	launchTime: at(0),
};
const L4_SPOT_USD = 0.4;

describe('accumulate', () => {
	it('charges from launch on the first run and starts the fixed cost', () => {
		const state = accumulate(INITIAL_SPEND_STATE, [SPOT_L4], () => L4_SPOT_USD, at(2));

		expect(state.computeUsd).toBeCloseTo(2 * L4_SPOT_USD * PRICE_MARGIN);
		expect(state.startedAt).toBe(at(2).toISOString());
		expect(state.lastTickAt).toBe(at(2).toISOString());
	});

	it('charges only the hours since the last run for an instance that was already counted', () => {
		const previous: SpendState = {
			startedAt: at(0).toISOString(),
			lastTickAt: at(1).toISOString(),
			computeUsd: 5,
		};
		const state = accumulate(previous, [SPOT_L4], () => L4_SPOT_USD, at(1.25));

		expect(state.computeUsd).toBeCloseTo(5 + 0.25 * L4_SPOT_USD * PRICE_MARGIN);
		expect(state.startedAt).toBe(previous.startedAt);
	});

	it('charges a host launched after the last run from its launch', () => {
		const previous: SpendState = {
			startedAt: at(0).toISOString(),
			lastTickAt: at(1).toISOString(),
			computeUsd: 0,
		};
		const late = { ...SPOT_L4, launchTime: at(1.2) };
		const state = accumulate(previous, [late], () => L4_SPOT_USD, at(1.25));

		expect(state.computeUsd).toBeCloseTo(0.05 * L4_SPOT_USD * PRICE_MARGIN);
	});
});

describe('estimatedSpendUsd', () => {
	it('adds the fixed daily cost since the meter started', () => {
		const state: SpendState = {
			startedAt: at(0).toISOString(),
			lastTickAt: at(36).toISOString(),
			computeUsd: 10,
		};

		expect(estimatedSpendUsd(state, at(36))).toBeCloseTo(10 + 1.5 * FIXED_USD_PER_DAY);
	});
});

describe('onDemandPrice', () => {
	it('throws for an instance type with no price', () => {
		expect(() => onDemandPrice('p5.48xlarge')).toThrow('No on-demand price for p5.48xlarge');
	});
});

describe('parseSpendState', () => {
	it('starts a fresh meter when no state is stored', () => {
		expect(parseSpendState(undefined)).toEqual(INITIAL_SPEND_STATE);
	});

	it('throws on malformed state instead of resetting the total', () => {
		expect(() => parseSpendState('{"computeUsd":"12"}')).toThrow('Spend meter state is malformed');
	});
});
