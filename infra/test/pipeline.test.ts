import * as cdk from 'aws-cdk-lib';
import { Capture, Template } from 'aws-cdk-lib/assertions';
import { MtgPipelineStack } from '../lib/pipeline-stack';

/** 07:00 UTC every Monday. */
const WEEKLY_REBUILD_CRON = 'cron(0 7 ? * MON *)';

describe('MtgPipelineStack', () => {
	const app = new cdk.App();
	const stack = new MtgPipelineStack(app, 'MtgServerPipeline', {
		githubOwner: 'itaifish',
		githubRepo: 'mtg-server',
		githubBranch: 'main',
		githubTokenSecretName: 'mtg-server/github-token',
		osPatchEpoch: '2026-11-30',
		env: { account: '123456789012', region: 'us-east-1' },
	});
	const template = Template.fromStack(stack);

	it('schedules the OS patch rebuild weekly', () => {
		template.hasResourceProperties('AWS::Events::Rule', {
			ScheduleExpression: WEEKLY_REBUILD_CRON,
			State: 'ENABLED',
		});
	});

	it('points the weekly rebuild at the pipeline', () => {
		const pipelineLogicalIds = Object.keys(template.findResources('AWS::CodePipeline::Pipeline'));
		expect(pipelineLogicalIds).toHaveLength(1);

		const targets = new Capture();
		template.hasResourceProperties('AWS::Events::Rule', {
			ScheduleExpression: WEEKLY_REBUILD_CRON,
			Targets: targets,
		});

		const captured = targets.asArray();
		expect(captured).toHaveLength(1);
		expect(captured[0].Arn['Fn::Join'][1]).toContainEqual({ Ref: pipelineLogicalIds[0] });
	});
});

describe('MtgPipelineStack with a pinned GitHub token version', () => {
	const VERSION_ID = 'a1b2c3d4-0000-0000-0000-000000000000';
	const stack = new MtgPipelineStack(new cdk.App(), 'MtgServerPipeline', {
		githubOwner: 'itaifish',
		githubRepo: 'mtg-server',
		githubTokenSecretName: 'mtg-server/github-token',
		githubTokenSecretVersionId: VERSION_ID,
		osPatchEpoch: '2026-11-30',
		env: { account: '123456789012', region: 'us-east-1' },
	});

	it('reads that version of the token', () => {
		expect(JSON.stringify(Template.fromStack(stack).toJSON())).toContain(
			`{{resolve:secretsmanager:mtg-server/github-token:SecretString:::${VERSION_ID}}}`,
		);
	});
});
