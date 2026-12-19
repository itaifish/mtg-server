import { StageName } from '../lib/infra-stack';
import { PIPELINE_STAGES } from '../lib/pipeline-stack';
import { STAGE_CAPACITY } from '../lib/stage-capacity';

const MIB_PER_GIB = 1024;

/** The memory sizes Fargate accepts for each CPU size, in MiB. */
const FARGATE_MEMORY_MIB: Record<number, readonly number[]> = {
	256: [512, 1024, 2048],
	512: [1, 2, 3, 4].map((gib) => gib * MIB_PER_GIB),
	1024: [2, 3, 4, 5, 6, 7, 8].map((gib) => gib * MIB_PER_GIB),
};

/** The integration suite passed against a one-vCPU server and timed out against a quarter vCPU. */
const INTEGRATION_SUITE_MIN_CPU = 1024;

describe('STAGE_CAPACITY', () => {
	it.each(Object.entries(STAGE_CAPACITY))(
		'gives %s a CPU and memory pair Fargate runs',
		(_, capacity) => {
			expect(FARGATE_MEMORY_MIB[capacity.cpu]).toContain(capacity.memoryLimitMiB);
		},
	);

	it.each(PIPELINE_STAGES)(
		'gives %s, which the integration suite runs against, one vCPU or more',
		(stage: StageName) => {
			expect(STAGE_CAPACITY[stage].cpu).toBeGreaterThanOrEqual(INTEGRATION_SUITE_MIN_CPU);
		},
	);
});
