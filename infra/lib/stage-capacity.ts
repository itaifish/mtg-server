import type { StageName } from './infra-stack';

/** The size and number of the game server tasks a stage runs. */
export interface StageCapacity {
	/** Fargate CPU units, where 1024 is one vCPU. */
	readonly cpu: number;
	readonly memoryLimitMiB: number;
	readonly desiredCount: number;
}

const ONE_VCPU = 1024;
const QUARTER_VCPU = 256;
const ONE_VCPU_MEMORY_MIB = 2048;
const QUARTER_VCPU_MEMORY_MIB = 512;

/**
 * The pipeline runs the whole integration suite against test and beta after each deploy.
 * The suite plays a game for each preset deck, all at the same time. With 23 decks and a quarter
 * vCPU, the task ran at 100% CPU for seven minutes, and the tests that ran beside those games timed out.
 */
const INTEGRATION_TESTED = {
	cpu: ONE_VCPU,
	memoryLimitMiB: ONE_VCPU_MEMORY_MIB,
	desiredCount: 1,
} as const;

const PROD_LIKE = {
	cpu: ONE_VCPU,
	memoryLimitMiB: ONE_VCPU_MEMORY_MIB,
	desiredCount: 2,
} as const;

export const STAGE_CAPACITY = {
	test: INTEGRATION_TESTED,
	beta: INTEGRATION_TESTED,
	gamma: PROD_LIKE,
	prod: PROD_LIKE,
	scratch: { cpu: QUARTER_VCPU, memoryLimitMiB: QUARTER_VCPU_MEMORY_MIB, desiredCount: 1 },
} as const satisfies Record<StageName, StageCapacity>;
