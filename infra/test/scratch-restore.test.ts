import * as cdk from 'aws-cdk-lib';
import { Template } from 'aws-cdk-lib/assertions';
import { MtgServerStack, SCRATCH_STAGE } from '../lib/infra-stack';
import { restoreSnapshotFromContext } from '../lib/restore-context';
import { maskAssetHashes } from './mask-asset-hashes';

const OS_PATCH_EPOCH = '2026-11-30';
const SNAPSHOT_ID = 'mtg-beta-restore-2026-12-15';
const ENV = { account: '123456789012', region: 'us-east-1' };

describe('scratch restore stack', () => {
	it('matches snapshot', () => {
		const app = new cdk.App();
		const stack = new MtgServerStack(app, 'MtgServer-scratch', {
			stage: SCRATCH_STAGE,
			osPatchEpoch: OS_PATCH_EPOCH,
			restoreSnapshotIdentifier: SNAPSHOT_ID,
			env: ENV,
		});
		expect(maskAssetHashes(Template.fromStack(stack).toJSON())).toMatchSnapshot();
	});

	it('refuses a snapshot on any stage but scratch', () => {
		const app = new cdk.App();
		expect(
			() =>
				new MtgServerStack(app, 'MtgServer-beta', {
					stage: 'beta',
					osPatchEpoch: OS_PATCH_EPOCH,
					restoreSnapshotIdentifier: SNAPSHOT_ID,
					env: ENV,
				}),
		).toThrow('Only the scratch stage restores from a snapshot, got stage beta.');
	});
});

describe('restoreSnapshotFromContext', () => {
	const nodeWith = (context: Record<string, string>) => new cdk.App({ context }).node;

	it('returns the snapshot for the scratch stage', () => {
		expect(restoreSnapshotFromContext(nodeWith({ restoreSnapshot: SNAPSHOT_ID }), 'scratch')).toBe(
			SNAPSHOT_ID,
		);
	});

	it('returns nothing when no stage and no snapshot is named', () => {
		expect(restoreSnapshotFromContext(nodeWith({}), undefined)).toBeUndefined();
	});

	it('needs a snapshot for the scratch stage', () => {
		expect(() => restoreSnapshotFromContext(nodeWith({}), 'scratch')).toThrow(
			'The scratch stage needs -c restoreSnapshot=<snapshot id or ARN>.',
		);
	});

	it.each([undefined, 'beta', 'prod'] as const)(
		'refuses a snapshot when the standalone stage is %s',
		(stage) => {
			expect(() =>
				restoreSnapshotFromContext(nodeWith({ restoreSnapshot: SNAPSHOT_ID }), stage),
			).toThrow('Context value restoreSnapshot needs -c standalone=scratch.');
		},
	);
});
