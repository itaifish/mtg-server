import * as cdk from 'aws-cdk-lib';
import { Template } from 'aws-cdk-lib/assertions';
import {
	ALARM_EMAIL_CONTEXT_KEY,
	ALARM_HTTPS_ENDPOINT_CONTEXT_KEY,
	AlarmSubscribers,
	alarmSubscribersFromContext,
	standaloneStageFromContext,
} from '../lib/alarm-subscriptions';
import { MtgServerStack } from '../lib/infra-stack';
import { MtgPipelineStack } from '../lib/pipeline-stack';

const ENV = { account: '123456789012', region: 'us-east-1' };
const OS_PATCH_EPOCH = '2026-11-30';
const ALARM_EMAIL = 'oncall@example.com';
const ALARM_HTTPS_ENDPOINT = 'https://alarms.example.com/sns';
const SUBSCRIPTION_TYPE = 'AWS::SNS::Subscription';

function subscriptionsOf(stack: cdk.Stack): unknown {
	return Template.fromStack(stack).findResources(SUBSCRIPTION_TYPE);
}

function serviceStack(subscribers: AlarmSubscribers): MtgServerStack {
	return new MtgServerStack(new cdk.App(), 'MtgServer-beta', {
		stage: 'beta',
		osPatchEpoch: OS_PATCH_EPOCH,
		env: ENV,
		...subscribers,
	});
}

describe('alarm topic subscriptions', () => {
	const cases: Record<string, AlarmSubscribers> = {
		'no subscriber': {},
		'an email address': { alarmEmail: ALARM_EMAIL },
		'an HTTPS endpoint': { alarmHttpsEndpoint: ALARM_HTTPS_ENDPOINT },
		'an email address and an HTTPS endpoint': {
			alarmEmail: ALARM_EMAIL,
			alarmHttpsEndpoint: ALARM_HTTPS_ENDPOINT,
		},
	};

	it.each(Object.entries(cases))('match the snapshot with %s', (_name, subscribers) => {
		expect(subscriptionsOf(serviceStack(subscribers))).toMatchSnapshot();
	});

	it('match the snapshot in every pipeline stage', () => {
		const pipeline = new MtgPipelineStack(new cdk.App(), 'MtgServerPipeline', {
			githubOwner: 'itaifish',
			githubRepo: 'mtg-server',
			githubTokenSecretName: 'mtg-server/github-token',
			osPatchEpoch: OS_PATCH_EPOCH,
			env: ENV,
			alarmEmail: ALARM_EMAIL,
			alarmHttpsEndpoint: ALARM_HTTPS_ENDPOINT,
		});

		const stageStacks = pipeline.node
			.findAll()
			.filter((construct): construct is MtgServerStack => construct instanceof MtgServerStack);
		const subscriptions = Object.fromEntries(
			stageStacks.map((stack) => [stack.stackName, subscriptionsOf(stack)]),
		);

		expect(subscriptions).toMatchSnapshot();
	});

	it('refuses an endpoint that is not HTTPS', () => {
		expect(() => serviceStack({ alarmHttpsEndpoint: 'http://alarms.example.com/sns' })).toThrow(
			`${ALARM_HTTPS_ENDPOINT_CONTEXT_KEY} must start with https://.`,
		);
	});
});

describe('alarmSubscribersFromContext', () => {
	function fromContext(context: Record<string, unknown>): AlarmSubscribers {
		return alarmSubscribersFromContext(new cdk.App({ context }).node);
	}

	it('reads both subscribers', () => {
		expect(
			fromContext({
				[ALARM_EMAIL_CONTEXT_KEY]: ALARM_EMAIL,
				[ALARM_HTTPS_ENDPOINT_CONTEXT_KEY]: ALARM_HTTPS_ENDPOINT,
			}),
		).toEqual({ alarmEmail: ALARM_EMAIL, alarmHttpsEndpoint: ALARM_HTTPS_ENDPOINT });
	});

	it('returns no subscriber when the context has none', () => {
		expect(fromContext({})).toEqual({ alarmEmail: undefined, alarmHttpsEndpoint: undefined });
	});

	it('treats an empty value as absent', () => {
		expect(
			fromContext({ [ALARM_EMAIL_CONTEXT_KEY]: '', [ALARM_HTTPS_ENDPOINT_CONTEXT_KEY]: '' }),
		).toEqual({ alarmEmail: undefined, alarmHttpsEndpoint: undefined });
	});

	it('refuses a value that is not a string', () => {
		expect(() => fromContext({ [ALARM_EMAIL_CONTEXT_KEY]: ['a@example.com'] })).toThrow(
			`Context value ${ALARM_EMAIL_CONTEXT_KEY} must be a string`,
		);
	});
});

describe('standaloneStageFromContext', () => {
	const stages = ['test', 'beta', 'gamma', 'prod'];

	function fromContext(context: Record<string, unknown>): string | undefined {
		return standaloneStageFromContext(new cdk.App({ context }).node, stages);
	}

	it('returns no stage when the context has none', () => {
		expect(fromContext({})).toBeUndefined();
	});

	it('returns the requested stage', () => {
		expect(fromContext({ standalone: 'gamma' })).toBe('gamma');
	});

	it('refuses a stage the app does not define', () => {
		expect(() => fromContext({ standalone: 'delta' })).toThrow(
			'Context value standalone must be one of test, beta, gamma, prod, got delta.',
		);
	});
});
