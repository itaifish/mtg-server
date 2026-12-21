/** Running total the spend meter keeps in SSM between runs. */
export interface SpendState {
	/** ISO time of the first meter run, which starts the fixed daily cost. */
	readonly startedAt: string | null;
	/** ISO time of the last meter run. */
	readonly lastTickAt: string | null;
	readonly computeUsd: number;
}

export const INITIAL_SPEND_STATE: SpendState = {
	startedAt: null,
	lastTickAt: null,
	computeUsd: 0,
};

export type Lifecycle = 'spot' | 'on-demand';

export interface RunningInstance {
	readonly instanceType: string;
	readonly availabilityZone: string;
	readonly lifecycle: Lifecycle;
	readonly launchTime: Date;
}

/** Dollars per hour for one instance. */
export type PriceOf = (instance: RunningInstance) => number;

const MS_PER_HOUR = 3_600_000;
const HOURS_PER_DAY = 24;

/** EBS, public IPv4, CloudWatch, S3, ECR and Lambda, from section 2 of the Experiment 1 spec. */
export const FIXED_USD_PER_DAY = 1;

/** The spec prices every instance at the current Spot price times 1.1. */
export const PRICE_MARGIN = 1.1;

/**
 * On-demand prices for the fleet's instance types in us-east-2, used only when a host runs
 * on demand (`-c onDemandGpu=true`).
 */
export const ON_DEMAND_USD_PER_HOUR = {
	'g6.2xlarge': 0.9776,
	'g5.2xlarge': 1.212,
	'g6.4xlarge': 1.3232,
	'g5.4xlarge': 1.624,
	'g6e.xlarge': 1.861,
	'g6e.2xlarge': 2.24208,
	'c8g.4xlarge': 0.63584,
} as const satisfies Record<string, number>;

/**
 * Adds the instance-hours since the last run to the total.
 *
 * An instance that stopped between two runs is never seen, so the meter can miss up to one
 * schedule interval per stopped instance. The $10 between the $190 alarm and the $200 budget
 * covers that.
 */
export function accumulate(
	state: SpendState,
	instances: readonly RunningInstance[],
	priceOf: PriceOf,
	now: Date,
): SpendState {
	const lastTick = state.lastTickAt === null ? null : new Date(state.lastTickAt);
	const addedUsd = instances.reduce((sum, instance) => {
		const from =
			lastTick !== null && lastTick > instance.launchTime ? lastTick : instance.launchTime;
		const hours = Math.max(0, now.getTime() - from.getTime()) / MS_PER_HOUR;
		return sum + hours * priceOf(instance) * PRICE_MARGIN;
	}, 0);
	return {
		startedAt: state.startedAt ?? now.toISOString(),
		lastTickAt: now.toISOString(),
		computeUsd: state.computeUsd + addedUsd,
	};
}

/** Compute spend plus the fixed daily cost since the meter started. */
export function estimatedSpendUsd(state: SpendState, now: Date): number {
	if (state.startedAt === null) {
		return state.computeUsd;
	}
	const days = (now.getTime() - new Date(state.startedAt).getTime()) / MS_PER_HOUR / HOURS_PER_DAY;
	return state.computeUsd + Math.max(0, days) * FIXED_USD_PER_DAY;
}

export function onDemandPrice(instanceType: string): number {
	if (!hasOnDemandPrice(instanceType)) {
		throw new Error(
			`No on-demand price for ${instanceType}. Add it to ON_DEMAND_USD_PER_HOUR in spend-accumulator.ts.`,
		);
	}
	return ON_DEMAND_USD_PER_HOUR[instanceType];
}

function hasOnDemandPrice(
	instanceType: string,
): instanceType is keyof typeof ON_DEMAND_USD_PER_HOUR {
	return Object.hasOwn(ON_DEMAND_USD_PER_HOUR, instanceType);
}

/**
 * Reads the stored state. A missing value starts a fresh meter. A malformed value throws, so a
 * bad write never resets the total to zero.
 */
export function parseSpendState(value: string | undefined): SpendState {
	if (value === undefined) {
		return INITIAL_SPEND_STATE;
	}
	const parsed: unknown = JSON.parse(value);
	if (!isSpendState(parsed)) {
		throw new Error(`Spend meter state is malformed: ${value}`);
	}
	return parsed;
}

function isSpendState(value: unknown): value is SpendState {
	if (typeof value !== 'object' || value === null) {
		return false;
	}
	const record = value as Record<string, unknown>;
	const isTime = (field: unknown) => field === null || typeof field === 'string';
	return (
		isTime(record.startedAt) &&
		isTime(record.lastTickAt) &&
		typeof record.computeUsd === 'number' &&
		Number.isFinite(record.computeUsd)
	);
}
