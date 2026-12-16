#!/usr/bin/env node
import 'source-map-support/register';
import * as cdk from 'aws-cdk-lib';
import {
	alarmSubscribersFromContext,
	contextString,
	GITHUB_TOKEN_VERSION_CONTEXT_KEY,
	standaloneStageFromContext,
} from '../lib/alarm-subscriptions';
import { MtgServerStack, StageName } from '../lib/infra-stack';
import { currentOsPatchEpoch } from '../lib/os-patch-epoch';
import { MtgPipelineStack } from '../lib/pipeline-stack';
import { restoreSnapshotFromContext } from '../lib/restore-context';

const app = new cdk.App();

// Resolved once so every stack in this synth carries the same epoch
const osPatchEpoch = currentOsPatchEpoch();

const alarmSubscribers = alarmSubscribersFromContext(app.node);

// The pipeline deploys test and beta. A standalone stack reuses a stage's fixed resource
// names, so one is synthesized only when `-c standalone=<stage>` asks for it.
const standaloneStages: readonly StageName[] = ['test', 'beta', 'gamma', 'prod', 'scratch'];
const standaloneStage = standaloneStageFromContext(app.node, standaloneStages);
const restoreSnapshotIdentifier = restoreSnapshotFromContext(app.node, standaloneStage);
if (standaloneStage) {
	new MtgServerStack(app, `MtgServer-${standaloneStage}`, {
		stage: standaloneStage,
		osPatchEpoch,
		restoreSnapshotIdentifier,
		...alarmSubscribers,
		env: {
			account: process.env.CDK_DEFAULT_ACCOUNT,
			region: process.env.CDK_DEFAULT_REGION,
		},
	});
}

// Self-mutating CI/CD pipeline
new MtgPipelineStack(app, 'MtgServerPipeline', {
	githubOwner: 'itaifish',
	githubRepo: 'mtg-server',
	githubBranch: 'main',
	githubTokenSecretName: 'mtg-server/github-token',
	githubTokenSecretVersionId: contextString(app.node, GITHUB_TOKEN_VERSION_CONTEXT_KEY),
	osPatchEpoch,
	...alarmSubscribers,
	env: {
		account: process.env.CDK_DEFAULT_ACCOUNT,
		region: process.env.CDK_DEFAULT_REGION,
	},
});
