import * as cdk from 'aws-cdk-lib';
import * as budgets from 'aws-cdk-lib/aws-budgets';
import * as cloudwatch from 'aws-cdk-lib/aws-cloudwatch';
import * as cloudwatch_actions from 'aws-cdk-lib/aws-cloudwatch-actions';
import * as events from 'aws-cdk-lib/aws-events';
import * as events_targets from 'aws-cdk-lib/aws-events-targets';
import * as iam from 'aws-cdk-lib/aws-iam';
import * as lambda from 'aws-cdk-lib/aws-lambda';
import * as lambda_nodejs from 'aws-cdk-lib/aws-lambda-nodejs';
import * as logs from 'aws-cdk-lib/aws-logs';
import * as sns from 'aws-cdk-lib/aws-sns';
import * as subscriptions from 'aws-cdk-lib/aws-sns-subscriptions';
import * as ssm from 'aws-cdk-lib/aws-ssm';
import { Construct } from 'constructs';
import { join } from 'node:path';
import {
	BUDGET,
	LOG_RETENTION,
	NAMES,
	NAT,
	SPEND_GUARD_NAMES,
	SPEND_METER,
	STOP_DENIED_ACTIONS,
	TAG_KEYS,
	TAGS,
} from './experiment1-config';
import { LAMBDA_ENV } from './lambda/environment';

const LAMBDA_DIR = join(__dirname, 'lambda');
const LAMBDA_HANDLER = 'handler';
const LAMBDA_TIMEOUT = cdk.Duration.minutes(1);
const LAMBDA_MEMORY_MB = 256;

const BUDGETS_PRINCIPAL = 'budgets.amazonaws.com';
const CLOUDWATCH_PRINCIPAL = 'cloudwatch.amazonaws.com';

const BUDGET_VALUES = {
	type: 'COST',
	timeUnit: 'ANNUALLY',
	currency: 'USD',
	notificationType: 'ACTUAL',
	comparison: 'GREATER_THAN',
	thresholdType: 'ABSOLUTE_VALUE',
	subscriberSns: 'SNS',
	subscriberEmail: 'EMAIL',
	actionType: 'APPLY_IAM_POLICY',
	approvalModel: 'AUTOMATIC',
} as const satisfies Record<string, string>;

/** Cost Explorer names a user tag filter `user:<key>$<value>`. */
const COST_TAG_FILTER = `user:${TAG_KEYS.project}$${TAGS.project}`;

const MS_PER_SECOND = 1000;

export interface SpendGuardProps {
	readonly region: string;
	/** Adds the `project` tag to the budget filter. Billing must have activated the tag first. */
	readonly costTagActive: boolean;
	readonly spendStateParameter: ssm.IStringParameter;
	/** The private subnet's route table, whose default route points at the run NAT gateway. */
	readonly privateRouteTableId: string;
}

/**
 * Stops the experiment before it spends $500.
 *
 * - The budget emails at $125, $250 and $375.
 * - At $500 the budget attaches a policy that denies new instances to the Admin role, and
 *   invokes the kill switch, which sets every project Auto Scaling group to 0.
 * - Budgets data lags 8 to 24 hours, so a meter estimates spend every 15 minutes from the
 *   running instances and the run NAT gateway. An alarm at $490 on that estimate also invokes
 *   the kill switch.
 * - The kill switch also deletes the run NAT gateway, and a reaper deletes one that outlives
 *   its run.
 */
export class SpendGuard extends Construct {
	constructor(scope: Construct, id: string, props: SpendGuardProps) {
		super(scope, id);
		const { account } = cdk.Stack.of(this);

		const budgetTopic = this.topic('BudgetTopic', NAMES.budgetTopic);
		const stopTopic = this.topic('StopTopic', NAMES.stopTopic);

		const natEnvironment = {
			[LAMBDA_ENV.privateRouteTableId]: props.privateRouteTableId,
			[LAMBDA_ENV.allocatedAtTagKey]: NAT.allocatedAtTagKey,
		};
		const killSwitch = this.nodeFunction(
			'KillSwitch',
			NAMES.killSwitchFunction,
			'kill-switch.ts',
			natEnvironment,
		);
		this.grantNatTeardown(killSwitch, props.privateRouteTableId);
		killSwitch.addToRolePolicy(
			new iam.PolicyStatement({
				actions: ['autoscaling:DescribeAutoScalingGroups'],
				resources: ['*'],
			}),
		);
		killSwitch.addToRolePolicy(
			new iam.PolicyStatement({
				actions: ['autoscaling:UpdateAutoScalingGroup'],
				resources: ['*'],
				conditions: {
					StringEquals: { [`autoscaling:ResourceTag/${TAG_KEYS.project}`]: TAGS.project },
				},
			}),
		);
		stopTopic.addSubscription(new subscriptions.LambdaSubscription(killSwitch));

		const spendMeter = this.nodeFunction('SpendMeter', NAMES.spendMeterFunction, 'spend-meter.ts', {
			[LAMBDA_ENV.stateParameter]: props.spendStateParameter.parameterName,
			[LAMBDA_ENV.metricNamespace]: SPEND_METER.namespace,
			[LAMBDA_ENV.metricName]: SPEND_METER.metricName,
			...natEnvironment,
		});
		spendMeter.addToRolePolicy(
			new iam.PolicyStatement({
				actions: [
					'ec2:DescribeInstances',
					'ec2:DescribeSpotPriceHistory',
					'ec2:DescribeNatGateways',
					'cloudwatch:GetMetricData',
					'pricing:GetProducts',
				],
				resources: ['*'],
			}),
		);
		spendMeter.addToRolePolicy(
			new iam.PolicyStatement({
				actions: ['cloudwatch:PutMetricData'],
				resources: ['*'],
				conditions: { StringEquals: { 'cloudwatch:namespace': SPEND_METER.namespace } },
			}),
		);
		props.spendStateParameter.grantRead(spendMeter);
		props.spendStateParameter.grantWrite(spendMeter);
		new events.Rule(this, 'SpendMeterSchedule', {
			schedule: events.Schedule.rate(cdk.Duration.minutes(SPEND_METER.scheduleMinutes)),
			targets: [new events_targets.LambdaFunction(spendMeter)],
		});

		const natReaper = this.nodeFunction('NatReaper', NAMES.natReaperFunction, 'nat-reaper.ts', {
			...natEnvironment,
			[LAMBDA_ENV.reapAfterMinutes]: String(NAT.reapAfterMinutes),
		});
		natReaper.addToRolePolicy(
			new iam.PolicyStatement({
				actions: ['autoscaling:DescribeAutoScalingGroups'],
				resources: ['*'],
			}),
		);
		this.grantNatTeardown(natReaper, props.privateRouteTableId);
		new events.Rule(this, 'NatReaperSchedule', {
			schedule: events.Schedule.rate(cdk.Duration.minutes(NAT.reaperScheduleMinutes)),
			targets: [new events_targets.LambdaFunction(natReaper)],
		});

		const spendAlarm = new cloudwatch.Alarm(this, 'EstimatedSpendAlarm', {
			alarmName: NAMES.spendAlarm,
			alarmDescription: `Estimated experiment spend reached $${SPEND_METER.alarmThresholdUsd}. The kill switch sets every mtg-bots Auto Scaling group to 0.`,
			metric: new cloudwatch.Metric({
				namespace: SPEND_METER.namespace,
				metricName: SPEND_METER.metricName,
				statistic: cloudwatch.Stats.MAXIMUM,
				period: cdk.Duration.minutes(SPEND_METER.scheduleMinutes),
			}),
			threshold: SPEND_METER.alarmThresholdUsd,
			comparisonOperator: cloudwatch.ComparisonOperator.GREATER_THAN_OR_EQUAL_TO_THRESHOLD,
			evaluationPeriods: 1,
			treatMissingData: cloudwatch.TreatMissingData.NOT_BREACHING,
		});
		spendAlarm.addAlarmAction(new cloudwatch_actions.SnsAction(stopTopic));
		stopTopic.addToResourcePolicy(
			new iam.PolicyStatement({
				principals: [new iam.ServicePrincipal(CLOUDWATCH_PRINCIPAL)],
				actions: ['sns:Publish'],
				resources: [stopTopic.topicArn],
				conditions: {
					StringEquals: { 'aws:SourceAccount': account },
					ArnLike: { 'aws:SourceArn': spendAlarm.alarmArn },
				},
			}),
		);

		const budget = new budgets.CfnBudget(this, 'Budget', {
			budget: {
				budgetName: SPEND_GUARD_NAMES.budget,
				budgetType: BUDGET_VALUES.type,
				timeUnit: BUDGET_VALUES.timeUnit,
				budgetLimit: { amount: BUDGET.limitUsd, unit: BUDGET_VALUES.currency },
				timePeriod: { start: epochSeconds(BUDGET.startDate) },
				costFilters: {
					Region: [props.region],
					...(props.costTagActive ? { TagKeyValue: [COST_TAG_FILTER] } : {}),
				},
			},
			notificationsWithSubscribers: [
				...BUDGET.notificationThresholdsUsd.map((threshold) =>
					budgetNotification(threshold, budgetTopic),
				),
				budgetNotification(BUDGET.stopThresholdUsd, stopTopic),
			],
		});

		const stopPolicy = new iam.ManagedPolicy(this, 'StopPolicy', {
			managedPolicyName: SPEND_GUARD_NAMES.stopPolicy,
			description: `Attached by the mtg-bots budget action at $${BUDGET.stopThresholdUsd}. Detach it to start instances again.`,
			statements: [
				new iam.PolicyStatement({
					effect: iam.Effect.DENY,
					actions: [...STOP_DENIED_ACTIONS],
					resources: ['*'],
				}),
			],
		});
		const stopTargetRoleArns = BUDGET.stopTargetRoles.map((role) =>
			cdk.Stack.of(this).formatArn({
				service: 'iam',
				region: '',
				resource: 'role',
				resourceName: role,
			}),
		);
		const actionRole = new iam.Role(this, 'BudgetActionRole', {
			assumedBy: new iam.ServicePrincipal(BUDGETS_PRINCIPAL, {
				conditions: { StringEquals: { 'aws:SourceAccount': account } },
			}),
		});
		actionRole.addToPolicy(
			new iam.PolicyStatement({
				actions: ['iam:AttachRolePolicy', 'iam:DetachRolePolicy'],
				resources: stopTargetRoleArns,
				conditions: { ArnEquals: { 'iam:PolicyARN': stopPolicy.managedPolicyArn } },
			}),
		);
		new budgets.CfnBudgetsAction(this, 'StopAction', {
			budgetName: budget.ref,
			notificationType: BUDGET_VALUES.notificationType,
			actionType: BUDGET_VALUES.actionType,
			actionThreshold: { type: BUDGET_VALUES.thresholdType, value: BUDGET.stopThresholdUsd },
			executionRoleArn: actionRole.roleArn,
			approvalModel: BUDGET_VALUES.approvalModel,
			definition: {
				iamActionDefinition: {
					policyArn: stopPolicy.managedPolicyArn,
					roles: [...BUDGET.stopTargetRoles],
				},
			},
			subscribers: [{ type: BUDGET_VALUES.subscriberEmail, address: BUDGET.email }],
		});
	}

	/** Lets `fn` delete the private default route, the project NAT gateway and its Elastic IP. */
	private grantNatTeardown(fn: lambda.IFunction, routeTableId: string): void {
		const projectTag = {
			StringEquals: { [`aws:ResourceTag/${TAG_KEYS.project}`]: TAGS.project },
		};
		fn.addToRolePolicy(
			new iam.PolicyStatement({
				actions: ['ec2:DescribeNatGateways', 'ec2:DescribeAddresses'],
				resources: ['*'],
			}),
		);
		fn.addToRolePolicy(
			new iam.PolicyStatement({
				actions: ['ec2:DeleteRoute'],
				resources: [
					cdk.Stack.of(this).formatArn({
						service: 'ec2',
						resource: 'route-table',
						resourceName: routeTableId,
					}),
				],
			}),
		);
		fn.addToRolePolicy(
			new iam.PolicyStatement({
				actions: ['ec2:DeleteNatGateway', 'ec2:ReleaseAddress'],
				resources: ['*'],
				conditions: projectTag,
			}),
		);
	}

	private topic(id: string, topicName: string): sns.Topic {
		const topic = new sns.Topic(this, id, { topicName, enforceSSL: true });
		topic.addSubscription(new subscriptions.EmailSubscription(BUDGET.email));
		topic.addToResourcePolicy(
			new iam.PolicyStatement({
				principals: [new iam.ServicePrincipal(BUDGETS_PRINCIPAL)],
				actions: ['sns:Publish'],
				resources: [topic.topicArn],
				conditions: {
					StringEquals: { 'aws:SourceAccount': cdk.Stack.of(this).account },
					ArnLike: {
						'aws:SourceArn': cdk.Stack.of(this).formatArn({
							service: 'budgets',
							region: '',
							resource: 'budget',
							resourceName: SPEND_GUARD_NAMES.budget,
						}),
					},
				},
			}),
		);
		return topic;
	}

	private nodeFunction(
		id: string,
		functionName: string,
		entry: string,
		environment: Record<string, string> = {},
	): lambda_nodejs.NodejsFunction {
		return new lambda_nodejs.NodejsFunction(this, id, {
			functionName,
			entry: join(LAMBDA_DIR, entry),
			handler: LAMBDA_HANDLER,
			runtime: lambda.Runtime.NODEJS_22_X,
			architecture: lambda.Architecture.ARM_64,
			timeout: LAMBDA_TIMEOUT,
			memorySize: LAMBDA_MEMORY_MB,
			environment: {
				[LAMBDA_ENV.projectTagKey]: TAG_KEYS.project,
				[LAMBDA_ENV.projectTagValue]: TAGS.project,
				...environment,
			},
			logGroup: new logs.LogGroup(this, `${id}Logs`, {
				logGroupName: `/aws/lambda/${functionName}`,
				retention: LOG_RETENTION,
				removalPolicy: cdk.RemovalPolicy.DESTROY,
			}),
		});
	}
}

function budgetNotification(
	thresholdUsd: number,
	topic: sns.ITopic,
): budgets.CfnBudget.NotificationWithSubscribersProperty {
	return {
		notification: {
			notificationType: BUDGET_VALUES.notificationType,
			comparisonOperator: BUDGET_VALUES.comparison,
			threshold: thresholdUsd,
			thresholdType: BUDGET_VALUES.thresholdType,
		},
		subscribers: [{ subscriptionType: BUDGET_VALUES.subscriberSns, address: topic.topicArn }],
	};
}

/** Budgets reads a start date as Unix epoch seconds. */
function epochSeconds(isoDate: string): string {
	return String(Date.parse(`${isoDate}T00:00:00Z`) / MS_PER_SECOND);
}
