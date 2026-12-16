import * as cdk from 'aws-cdk-lib';
import { StageName } from '../lib/infra-stack';
import { STAGE_DURABILITY } from '../lib/stage-durability';

const EXPECTED_RETENTION_DAYS = {
	test: 1,
	beta: 7,
	gamma: 14,
	prod: 14,
	scratch: 1,
} as const satisfies Record<StageName, number>;

const PROD_LIKE: readonly StageName[] = ['gamma', 'prod'];
const DEV: readonly StageName[] = ['test', 'beta'];

describe('STAGE_DURABILITY', () => {
	it.each(Object.entries(EXPECTED_RETENTION_DAYS))(
		'keeps %s backups for %i days',
		(stage, days) => {
			expect(STAGE_DURABILITY[stage as StageName].backupRetentionDays).toBe(days);
		},
	);

	it.each(PROD_LIKE)('protects the %s database and card images', (stage) => {
		const durability = STAGE_DURABILITY[stage];
		expect(durability.databaseDeletionProtection).toBe(true);
		expect(durability.keepAutomatedBackupsAfterDelete).toBe(true);
		expect(durability.cardImagesVersioned).toBe(true);
		expect(durability.cardImagesRemovalPolicy).toBe(cdk.RemovalPolicy.RETAIN);
	});

	it.each(DEV)('lets a %s stack delete clean up after itself', (stage) => {
		const durability = STAGE_DURABILITY[stage];
		expect(durability.databaseDeletionProtection).toBe(false);
		expect(durability.cardImagesRemovalPolicy).toBe(cdk.RemovalPolicy.DESTROY);
	});

	it.each([...DEV, ...PROD_LIKE])('snapshots the %s database when it is deleted', (stage) => {
		expect(STAGE_DURABILITY[stage].databaseRemovalPolicy).toBe(cdk.RemovalPolicy.SNAPSHOT);
	});

	it('drops the scratch database, which is a copy of a snapshot', () => {
		expect(STAGE_DURABILITY.scratch.databaseRemovalPolicy).toBe(cdk.RemovalPolicy.DESTROY);
		expect(STAGE_DURABILITY.scratch.databaseDeletionProtection).toBe(false);
	});
});
