import * as cdk from 'aws-cdk-lib';
import * as sns from 'aws-cdk-lib/aws-sns';
import * as subscriptions from 'aws-cdk-lib/aws-sns-subscriptions';
import { Node } from 'constructs';

export const ALARM_EMAIL_CONTEXT_KEY = 'alarmEmail';
export const ALARM_HTTPS_ENDPOINT_CONTEXT_KEY = 'alarmHttpsEndpoint';
export const STANDALONE_STAGE_CONTEXT_KEY = 'standalone';
export const GITHUB_TOKEN_VERSION_CONTEXT_KEY = 'githubTokenVersionId';

const HTTPS_SCHEME = 'https://';

export interface AlarmSubscribers {
	/**
	 * Address that receives every alarm of the stage. SNS mails it a confirmation link, and
	 * no alarm arrives until someone opens that link.
	 */
	readonly alarmEmail?: string;
	/**
	 * `https://` URL that SNS posts every alarm of the stage to. SNS first posts a
	 * `SubscriptionConfirmation` message, and the endpoint has to confirm it.
	 */
	readonly alarmHttpsEndpoint?: string;
}

/** The context value at `key`, or undefined when it is missing or empty. */
export function contextString(node: Node, key: string): string | undefined {
	const value: unknown = node.tryGetContext(key);
	if (value === undefined || value === null || value === '') {
		return undefined;
	}
	if (typeof value !== 'string') {
		throw new Error(`Context value ${key} must be a string, got ${JSON.stringify(value)}.`);
	}
	return value;
}

/** The standalone stage that `-c standalone=<stage>` names, or undefined when none was requested. */
export function standaloneStageFromContext<S extends string>(
	node: Node,
	stages: readonly S[],
): S | undefined {
	const value = contextString(node, STANDALONE_STAGE_CONTEXT_KEY);
	if (value === undefined) {
		return undefined;
	}
	const stage = stages.find((candidate) => candidate === value);
	if (!stage) {
		throw new Error(
			`Context value ${STANDALONE_STAGE_CONTEXT_KEY} must be one of ${stages.join(', ')}, got ${value}.`,
		);
	}
	return stage;
}

/** Reads the subscribers from `-c alarmEmail=...` and `-c alarmHttpsEndpoint=...`, or from `cdk.json`. */
export function alarmSubscribersFromContext(node: Node): AlarmSubscribers {
	return {
		alarmEmail: contextString(node, ALARM_EMAIL_CONTEXT_KEY),
		alarmHttpsEndpoint: contextString(node, ALARM_HTTPS_ENDPOINT_CONTEXT_KEY),
	};
}

/** Subscribes each subscriber that is set. A topic with no subscriber set gets no subscription. */
export function subscribeToAlarms(topic: sns.ITopic, subscribers: AlarmSubscribers): void {
	const { alarmEmail, alarmHttpsEndpoint } = subscribers;

	if (alarmEmail) {
		topic.addSubscription(new subscriptions.EmailSubscription(alarmEmail));
	}

	if (alarmHttpsEndpoint) {
		if (
			!cdk.Token.isUnresolved(alarmHttpsEndpoint) &&
			!alarmHttpsEndpoint.startsWith(HTTPS_SCHEME)
		) {
			// The URL can carry a secret token, so the message leaves it out.
			throw new Error(`${ALARM_HTTPS_ENDPOINT_CONTEXT_KEY} must start with ${HTTPS_SCHEME}.`);
		}
		topic.addSubscription(
			new subscriptions.UrlSubscription(alarmHttpsEndpoint, {
				protocol: sns.SubscriptionProtocol.HTTPS,
			}),
		);
	}
}
