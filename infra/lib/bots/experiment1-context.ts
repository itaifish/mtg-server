import { Node } from 'constructs';
import { contextString } from '../alarm-subscriptions';
import { CONTEXT_KEYS, EXPERIMENT1_ENV } from './experiment1-config';

const ZONE_SUFFIX = /^[a-z]$/;
const FLAG_VALUES = {
	true: true,
	false: false,
} as const satisfies Record<string, boolean>;

export interface Experiment1Context {
	readonly availabilityZone: string;
	readonly onDemandGpu: boolean;
	readonly costTagActive: boolean;
}

/**
 * Reads `-c az=<zone>`, `-c onDemandGpu=true` and `-c costTagActive=true`.
 *
 * The zone has no default. The operator picks it from the Spot placement scores on the day of
 * the deploy, and a default would quietly place the fleet in a zone nobody checked.
 */
export function experiment1ContextFrom(node: Node): Experiment1Context {
	return {
		availabilityZone: availabilityZoneFrom(node),
		onDemandGpu: flagFrom(node, CONTEXT_KEYS.onDemandGpu),
		costTagActive: flagFrom(node, CONTEXT_KEYS.costTagActive),
	};
}

function availabilityZoneFrom(node: Node): string {
	const key = CONTEXT_KEYS.availabilityZone;
	const zone = contextString(node, key);
	if (zone === undefined) {
		throw new Error(
			`Context value ${key} is required. Pass -c ${key}=${EXPERIMENT1_ENV.region}a, using the zone the Spot placement scores picked.`,
		);
	}
	const suffix = zone.slice(EXPERIMENT1_ENV.region.length);
	if (!zone.startsWith(EXPERIMENT1_ENV.region) || !ZONE_SUFFIX.test(suffix)) {
		throw new Error(
			`Context value ${key} must be a zone in ${EXPERIMENT1_ENV.region}, such as ${EXPERIMENT1_ENV.region}a, got ${zone}.`,
		);
	}
	return zone;
}

/** `cdk -c key=true` passes the string `true`, and `cdk.json` can hold a boolean. */
function flagFrom(node: Node, key: string): boolean {
	const value: unknown = node.tryGetContext(key);
	if (value === undefined || value === null) {
		return false;
	}
	if (typeof value === 'boolean') {
		return value;
	}
	if (typeof value !== 'string' || !isFlagValue(value)) {
		throw new Error(`Context value ${key} must be true or false, got ${JSON.stringify(value)}.`);
	}
	return FLAG_VALUES[value];
}

function isFlagValue(value: string): value is keyof typeof FLAG_VALUES {
	return Object.hasOwn(FLAG_VALUES, value);
}
