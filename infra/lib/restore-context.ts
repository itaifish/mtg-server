import { Node } from 'constructs';
import { contextString } from './alarm-subscriptions';
import { SCRATCH_STAGE, StageName } from './infra-stack';

export const RESTORE_SNAPSHOT_CONTEXT_KEY = 'restoreSnapshot';

/**
 * The snapshot that `-c restoreSnapshot=<id>` names for the standalone stack. The scratch stage
 * needs one and no other stage accepts one, so a restore can never replace a live database.
 */
export function restoreSnapshotFromContext(
	node: Node,
	standaloneStage: StageName | undefined,
): string | undefined {
	const snapshot = contextString(node, RESTORE_SNAPSHOT_CONTEXT_KEY);
	const isScratch = standaloneStage === SCRATCH_STAGE;
	if (isScratch && snapshot === undefined) {
		throw new Error(
			`The ${SCRATCH_STAGE} stage needs -c ${RESTORE_SNAPSHOT_CONTEXT_KEY}=<snapshot id or ARN>.`,
		);
	}
	if (!isScratch && snapshot !== undefined) {
		throw new Error(
			`Context value ${RESTORE_SNAPSHOT_CONTEXT_KEY} needs -c standalone=${SCRATCH_STAGE}.`,
		);
	}
	return snapshot;
}
