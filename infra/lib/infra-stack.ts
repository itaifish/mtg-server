import * as cdk from 'aws-cdk-lib';
import * as apigateway from 'aws-cdk-lib/aws-apigateway';
import * as cloudwatch from 'aws-cdk-lib/aws-cloudwatch';
import * as cloudwatch_actions from 'aws-cdk-lib/aws-cloudwatch-actions';
import * as ec2 from 'aws-cdk-lib/aws-ec2';
import * as ecr_assets from 'aws-cdk-lib/aws-ecr-assets';
import * as ecs from 'aws-cdk-lib/aws-ecs';
import * as ecs_patterns from 'aws-cdk-lib/aws-ecs-patterns';
import * as elbv2 from 'aws-cdk-lib/aws-elasticloadbalancingv2';
import * as elbv2_targets from 'aws-cdk-lib/aws-elasticloadbalancingv2-targets';
import * as iam from 'aws-cdk-lib/aws-iam';
import * as logs from 'aws-cdk-lib/aws-logs';
import * as rds from 'aws-cdk-lib/aws-rds';
import * as s3 from 'aws-cdk-lib/aws-s3';
import * as sns from 'aws-cdk-lib/aws-sns';
import { Construct } from 'constructs';
import { AlarmSubscribers, subscribeToAlarms } from './alarm-subscriptions';
import { OS_PATCH_EPOCH_BUILD_ARG } from './os-patch-epoch';
import { STAGE_CAPACITY } from './stage-capacity';
import { STAGE_DURABILITY } from './stage-durability';

export type StageName = 'test' | 'beta' | 'gamma' | 'prod' | 'scratch';

/** The stage that a restored snapshot is deployed into before anyone trusts the restore. */
export const SCRATCH_STAGE = 'scratch' satisfies StageName;

export interface MtgServerStackProps extends cdk.StackProps, AlarmSubscribers {
	readonly stage: StageName;
	/** `YYYY-MM-DD` build arg that moves the container asset hash weekly. See `os-patch-epoch.ts`. */
	readonly osPatchEpoch: string;
	/**
	 * RDS snapshot identifier or ARN that the database is created from. Only the scratch stage
	 * takes one, because a new value replaces the database of the stack it is set on.
	 */
	readonly restoreSnapshotIdentifier?: string;
}

const DB_ADMIN_USER = 'mtg_admin';
const DB_NAME = 'mtg';

/**
 * ECS keeps every running task in service until its replacement passes the load balancer
 * health check.
 */
const FARGATE_MIN_HEALTHY_PERCENT = 100;

const NLB_LISTENER_PORT = 80;
const ALB_LISTENER_PORT = 80;

/** The ECS log driver names each log stream `<prefix>/<container>/<task id>`. */
const SERVICE_LOG_STREAM_PREFIX = 'MtgService';
const STICKINESS_ENABLED_ATTRIBUTE = 'stickiness.enabled';

/**
 * The server writes these metrics as CloudWatch Embedded Metric Format log lines.
 * `server/src/telemetry/metrics.rs` defines the same names, and a test checks that they match.
 */
export const EMF_NAMESPACE = 'MtgServer';
export const EMF_STAGE_DIMENSION = 'Stage';
export const EMF_METRICS = {
	requests: 'Requests',
	faults: 'Faults',
	latency: 'Latency',
	versionConflictRetries: 'VersionConflictRetries',
	unimplementedHits: 'UnimplementedHits',
	databaseErrors: 'DatabaseErrors',
	activeGames: 'ActiveGames',
} as const satisfies Record<string, string>;

/** Container Insights publishes the running task count of each service here. */
const CONTAINER_INSIGHTS_NAMESPACE = 'ECS/ContainerInsights';
const RUNNING_TASK_COUNT_METRIC = 'RunningTaskCount';

const CLOUDWATCH_SERVICE_PRINCIPAL = 'cloudwatch.amazonaws.com';
const SNS_PUBLISH_ACTION = 'sns:Publish';

const ALARM_PERIOD = cdk.Duration.minutes(1);
/** A sustained alarm fires when 3 of the last 5 one-minute periods breach. */
const SUSTAINED_EVALUATION_PERIODS = 5;
const SUSTAINED_DATAPOINTS_TO_ALARM = 3;
/** `Faults` is 1 for a 5xx response and 0 otherwise, so its average is the 5xx rate. */
const FAULT_RATE_THRESHOLD = 0.05;
const P99_LATENCY_THRESHOLD_MS = 1000;
const DASHBOARD_WIDGET_WIDTH = 8;

/** Gamma and prod are "prod-like" in terms of resource allocation. */
function isProdLike(stage: StageName): boolean {
	return stage === 'gamma' || stage === 'prod';
}

export class MtgServerStack extends cdk.Stack {
	public readonly vpc: ec2.Vpc;
	public readonly database: rds.DatabaseInstance | rds.DatabaseInstanceFromSnapshot;
	public readonly dbSecurityGroup: ec2.SecurityGroup;
	public readonly cardImagesBucket: s3.Bucket;
	public readonly fargateService: ecs_patterns.ApplicationLoadBalancedFargateService;
	public readonly api: apigateway.RestApi;
	public readonly apiKey: apigateway.IApiKey;
	public readonly integTestApiKey: apigateway.IApiKey;

	constructor(scope: Construct, id: string, props: MtgServerStackProps) {
		super(scope, id, props);

		const { stage } = props;
		const prodLike = isProdLike(stage);
		const durability = STAGE_DURABILITY[stage];

		// VPC
		this.vpc = new ec2.Vpc(this, 'MtgVpc', {
			maxAzs: 2,
			natGateways: prodLike ? 2 : 1,
		});

		// --- RDS ---

		this.dbSecurityGroup = new ec2.SecurityGroup(this, 'DbSecurityGroup', {
			vpc: this.vpc,
			description: `Security group for MTG Server RDS instance (${stage})`,
			allowAllOutbound: false,
		});

		if (props.restoreSnapshotIdentifier !== undefined && stage !== SCRATCH_STAGE) {
			throw new Error(
				`Only the ${SCRATCH_STAGE} stage restores from a snapshot, got stage ${stage}.`,
			);
		}

		const databaseProps = {
			engine: rds.DatabaseInstanceEngine.postgres({
				version: rds.PostgresEngineVersion.VER_16,
			}),
			instanceType: prodLike
				? ec2.InstanceType.of(ec2.InstanceClass.R6G, ec2.InstanceSize.LARGE)
				: ec2.InstanceType.of(ec2.InstanceClass.T4G, ec2.InstanceSize.MICRO),
			vpc: this.vpc,
			vpcSubnets: { subnetType: ec2.SubnetType.PRIVATE_WITH_EGRESS },
			securityGroups: [this.dbSecurityGroup],
			multiAz: prodLike,
			allocatedStorage: 20,
			maxAllocatedStorage: prodLike ? 100 : 40,
			storageEncrypted: true,
			backupRetention: cdk.Duration.days(durability.backupRetentionDays),
			deleteAutomatedBackups: !durability.keepAutomatedBackupsAfterDelete,
			deletionProtection: durability.databaseDeletionProtection,
			removalPolicy: durability.databaseRemovalPolicy,
		};

		// A snapshot already holds the database and the admin user, so the restored instance
		// keeps them and only gets a new generated password. CDK names that secret, so it cannot
		// collide with the secret of the stage the snapshot came from.
		this.database =
			props.restoreSnapshotIdentifier === undefined
				? new rds.DatabaseInstance(this, 'MtgDatabase', {
						...databaseProps,
						databaseName: DB_NAME,
						credentials: rds.Credentials.fromGeneratedSecret(DB_ADMIN_USER, {
							secretName: `mtg-server/${stage}/db-credentials`,
						}),
					})
				: new rds.DatabaseInstanceFromSnapshot(this, 'MtgDatabase', {
						...databaseProps,
						snapshotIdentifier: props.restoreSnapshotIdentifier,
						credentials: rds.SnapshotCredentials.fromGeneratedSecret(DB_ADMIN_USER),
					});

		// --- S3 ---

		const destroyCardImages = durability.cardImagesRemovalPolicy === cdk.RemovalPolicy.DESTROY;
		this.cardImagesBucket = new s3.Bucket(this, 'CardImagesBucket', {
			bucketName: `mtg-card-images-${stage}-${this.account}`,
			blockPublicAccess: s3.BlockPublicAccess.BLOCK_ALL,
			encryption: s3.BucketEncryption.S3_MANAGED,
			enforceSSL: true,
			versioned: durability.cardImagesVersioned,
			removalPolicy: durability.cardImagesRemovalPolicy,
			autoDeleteObjects: destroyCardImages,
		});

		// --- ECS Fargate (internal ALB) ---

		// Container Insights publishes the running task count that the task count alarm reads.
		const cluster = new ecs.Cluster(this, 'MtgCluster', {
			vpc: this.vpc,
			containerInsightsV2: ecs.ContainerInsights.ENABLED,
		});

		const serviceLogs = new logs.LogGroup(this, 'ServiceLogs', {
			retention: prodLike ? logs.RetentionDays.THREE_MONTHS : logs.RetentionDays.ONE_MONTH,
			removalPolicy: stage === 'prod' ? cdk.RemovalPolicy.RETAIN : cdk.RemovalPolicy.DESTROY,
		});

		const { cpu, memoryLimitMiB, desiredCount } = STAGE_CAPACITY[stage];

		this.fargateService = new ecs_patterns.ApplicationLoadBalancedFargateService(
			this,
			'MtgService',
			{
				cluster,
				cpu,
				memoryLimitMiB,
				desiredCount,
				taskImageOptions: {
					image: ecs.ContainerImage.fromAsset('..', {
						file: 'Dockerfile',
						// Fargate runs these tasks on x86_64. Without this, an arm64 host such as
						// an Apple Silicon Mac builds an arm64 image that cannot start there.
						platform: ecr_assets.Platform.LINUX_AMD64,
						buildArgs: { [OS_PATCH_EPOCH_BUILD_ARG]: props.osPatchEpoch },
					}),
					containerPort: 13734,
					logDriver: ecs.LogDrivers.awsLogs({
						streamPrefix: SERVICE_LOG_STREAM_PREFIX,
						logGroup: serviceLogs,
					}),
					environment: {
						RUST_LOG: 'info',
						STAGE: stage,
					},
					secrets: {
						DB_SECRET: ecs.Secret.fromSecretsManager(this.database.secret!),
					},
				},
				publicLoadBalancer: false,
				circuitBreaker: { rollback: true },
				minHealthyPercent: FARGATE_MIN_HEALTHY_PERCENT,
			},
		);

		// Allow Fargate tasks to connect to RDS
		this.dbSecurityGroup.addIngressRule(
			this.fargateService.service.connections.securityGroups[0],
			ec2.Port.tcp(5432),
			'Allow Postgres from Fargate tasks',
		);

		// Health check on the ALB target group
		this.fargateService.targetGroup.configureHealthCheck({
			path: '/ping',
			healthyHttpCodes: '200',
		});

		// Every read checks the game version in the database, so any task can serve any game.
		// CloudFormation leaves an attribute alone when a template stops listing it, so
		// stickiness is turned off explicitly in target groups that had it on.
		this.fargateService.targetGroup.setAttribute(STICKINESS_ENABLED_ATTRIBUTE, 'false');

		// --- API Gateway ---

		const nlbSg = new ec2.SecurityGroup(this, 'NlbSecurityGroup', {
			vpc: this.vpc,
			description: 'Security group for NLB in front of ALB',
			allowAllOutbound: true,
		});
		nlbSg.addIngressRule(
			ec2.Peer.ipv4(this.vpc.vpcCidrBlock),
			ec2.Port.tcp(NLB_LISTENER_PORT),
			'Allow inbound HTTP from inside the VPC',
		);

		// API Gateway reaches the NLB through the VPC link, which is PrivateLink traffic.
		// When inbound rules apply to PrivateLink traffic, the source is the client address, and
		// API Gateway's addresses are not in this VPC. A REST API VPC link has no security group
		// to allow instead. The NLB therefore skips its inbound rules for PrivateLink traffic,
		// and the VPC CIDR rule above covers every other source.
		const nlb = new elbv2.NetworkLoadBalancer(this, 'MtgNlb', {
			vpc: this.vpc,
			internetFacing: false,
			crossZoneEnabled: true,
			securityGroups: [nlbSg],
			enforceSecurityGroupInboundRulesOnPrivateLinkTraffic: false,
		});

		const nlbListener = nlb.addListener('NlbListener', { port: NLB_LISTENER_PORT });

		const nlbTargetGroup = nlbListener.addTargets('AlbTarget', {
			port: ALB_LISTENER_PORT,
			targets: [new elbv2_targets.AlbListenerTarget(this.fargateService.listener)],
			healthCheck: {
				protocol: elbv2.Protocol.HTTP,
				path: '/ping',
			},
		});

		const vpcLink = new apigateway.VpcLink(this, 'VpcLink', {
			targets: [nlb],
		});

		const nlbDns = nlb.loadBalancerDnsName;

		const pingIntegration = new apigateway.Integration({
			type: apigateway.IntegrationType.HTTP_PROXY,
			integrationHttpMethod: 'GET',
			uri: `http://${nlbDns}/ping`,
			options: {
				connectionType: apigateway.ConnectionType.VPC_LINK,
				vpcLink,
			},
		});

		const proxyIntegration = new apigateway.Integration({
			type: apigateway.IntegrationType.HTTP_PROXY,
			integrationHttpMethod: 'ANY',
			uri: `http://${nlbDns}/{proxy}`,
			options: {
				connectionType: apigateway.ConnectionType.VPC_LINK,
				vpcLink,
				requestParameters: {
					'integration.request.path.proxy': 'method.request.path.proxy',
				},
			},
		});

		this.api = new apigateway.RestApi(this, 'MtgApi', {
			restApiName: `mtg-server-${stage}`,
			deployOptions: {
				stageName: stage,
				throttlingRateLimit: 500,
				throttlingBurstLimit: 1000,
			},
		});

		// /ping is open with no API key.
		const pingResource = this.api.root.addResource('ping');
		pingResource.addMethod('GET', pingIntegration, { apiKeyRequired: false });

		// Every other route requires an API key.
		const proxyResource = this.api.root.addResource('{proxy+}');
		proxyResource.addMethod('ANY', proxyIntegration, {
			apiKeyRequired: true,
			requestParameters: { 'method.request.path.proxy': true },
		});

		// API keys
		this.apiKey = this.api.addApiKey('MtgApiKey', {
			apiKeyName: `mtg-server-${stage}-key`,
		});

		this.integTestApiKey = this.api.addApiKey('IntegTestApiKey', {
			apiKeyName: `mtg-server-${stage}-integ-test-key`,
		});

		const usagePlan = this.api.addUsagePlan('MtgUsagePlan', {
			name: `mtg-server-${stage}-usage-plan`,
			throttle: {
				rateLimit: 500,
				burstLimit: 1000,
			},
			apiStages: [{ api: this.api, stage: this.api.deploymentStage }],
		});

		usagePlan.addApiKey(this.apiKey);
		usagePlan.addApiKey(this.integTestApiKey);

		const alarmTopic = this.addAlarms(stage, desiredCount, cluster, nlbTargetGroup, props);

		// Outputs
		new cdk.CfnOutput(this, 'AlarmTopicArn', {
			value: alarmTopic.topicArn,
			description: 'SNS topic that every alarm notifies',
		});

		new cdk.CfnOutput(this, 'ApiUrl', {
			value: this.api.url,
			description: 'API Gateway URL for the MTG server',
		});

		new cdk.CfnOutput(this, 'ApiKeyId', {
			value: this.apiKey.keyId,
			description:
				'API Key ID (retrieve value with: aws apigateway get-api-key --api-key <id> --include-value)',
		});

		new cdk.CfnOutput(this, 'IntegTestApiKeyId', {
			value: this.integTestApiKey.keyId,
			description: 'Integration test API Key ID',
		});

		new cdk.CfnOutput(this, 'LoadBalancerDns', {
			value: this.fargateService.loadBalancer.loadBalancerDnsName,
			description: 'Internal ALB DNS name (not publicly accessible)',
		});

		new cdk.CfnOutput(this, 'DbEndpoint', {
			value: this.database.dbInstanceEndpointAddress,
			description: 'RDS PostgreSQL endpoint',
		});

		new cdk.CfnOutput(this, 'DbSecretArn', {
			value: this.database.secret?.secretArn ?? 'N/A',
			description: 'ARN of the Secrets Manager secret for DB credentials',
		});

		new cdk.CfnOutput(this, 'CardImagesBucketName', {
			value: this.cardImagesBucket.bucketName,
			description: 'S3 bucket for card images',
		});
	}

	private emfMetric(
		stage: StageName,
		metricName: string,
		statistic: string,
		label: string,
	): cloudwatch.Metric {
		return new cloudwatch.Metric({
			namespace: EMF_NAMESPACE,
			metricName,
			dimensionsMap: { [EMF_STAGE_DIMENSION]: stage },
			statistic,
			period: ALARM_PERIOD,
			label,
		});
	}

	/** Creates the alarms, the topic they notify and the stage dashboard, and returns the topic. */
	private addAlarms(
		stage: StageName,
		desiredCount: number,
		cluster: ecs.Cluster,
		nlbTargetGroup: elbv2.NetworkTargetGroup,
		subscribers: AlarmSubscribers,
	): sns.Topic {
		const alarmNamePrefix = `mtg-server-${stage}-`;

		const topic = new sns.Topic(this, 'AlarmTopic', {
			topicName: `mtg-server-${stage}-alarms`,
			enforceSSL: true,
		});
		// `enforceSSL` gives the topic a policy, and that policy replaces the default one that
		// lets the account publish. Without this statement every alarm action fails with
		// "CloudWatch Alarms is not authorized to perform: SNS:Publish".
		topic.addToResourcePolicy(
			new iam.PolicyStatement({
				sid: 'AllowStageAlarmsToPublish',
				actions: [SNS_PUBLISH_ACTION],
				principals: [new iam.ServicePrincipal(CLOUDWATCH_SERVICE_PRINCIPAL)],
				resources: [topic.topicArn],
				conditions: {
					ArnLike: {
						'aws:SourceArn': this.formatArn({
							service: 'cloudwatch',
							resource: 'alarm',
							resourceName: `${alarmNamePrefix}*`,
							arnFormat: cdk.ArnFormat.COLON_RESOURCE_NAME,
						}),
					},
				},
			}),
		);
		subscribeToAlarms(topic, subscribers);

		const metric = {
			requests: this.emfMetric(stage, EMF_METRICS.requests, cloudwatch.Stats.SUM, 'Requests'),
			faultRate: this.emfMetric(stage, EMF_METRICS.faults, cloudwatch.Stats.AVERAGE, '5xx rate'),
			p50Latency: this.emfMetric(stage, EMF_METRICS.latency, cloudwatch.Stats.p(50), 'p50 latency'),
			p99Latency: this.emfMetric(stage, EMF_METRICS.latency, cloudwatch.Stats.p(99), 'p99 latency'),
			versionConflictRetries: this.emfMetric(
				stage,
				EMF_METRICS.versionConflictRetries,
				cloudwatch.Stats.SUM,
				'Version conflict retries',
			),
			unimplementedHits: this.emfMetric(
				stage,
				EMF_METRICS.unimplementedHits,
				cloudwatch.Stats.SUM,
				'Unimplemented hits',
			),
			databaseErrors: this.emfMetric(
				stage,
				EMF_METRICS.databaseErrors,
				cloudwatch.Stats.SUM,
				'Database errors',
			),
			activeGames: this.emfMetric(
				stage,
				EMF_METRICS.activeGames,
				cloudwatch.Stats.MAXIMUM,
				'Active games',
			),
			runningTasks: new cloudwatch.Metric({
				namespace: CONTAINER_INSIGHTS_NAMESPACE,
				metricName: RUNNING_TASK_COUNT_METRIC,
				dimensionsMap: {
					ClusterName: cluster.clusterName,
					ServiceName: this.fargateService.service.serviceName,
				},
				statistic: cloudwatch.Stats.MINIMUM,
				period: ALARM_PERIOD,
				label: 'Running tasks',
			}),
			albUnhealthyHosts: this.fargateService.targetGroup.metrics.unhealthyHostCount({
				statistic: cloudwatch.Stats.MAXIMUM,
				period: ALARM_PERIOD,
				label: 'ALB unhealthy hosts',
			}),
			nlbUnhealthyHosts: nlbTargetGroup.metrics.unHealthyHostCount({
				statistic: cloudwatch.Stats.MAXIMUM,
				period: ALARM_PERIOD,
				label: 'NLB unhealthy hosts',
			}),
		};

		const sustained = {
			evaluationPeriods: SUSTAINED_EVALUATION_PERIODS,
			datapointsToAlarm: SUSTAINED_DATAPOINTS_TO_ALARM,
		};
		const immediate = { evaluationPeriods: 1, datapointsToAlarm: 1 };
		const above = cloudwatch.ComparisonOperator.GREATER_THAN_THRESHOLD;

		const alarms: Record<string, Omit<cloudwatch.AlarmProps, 'alarmName'>> = {
			FaultRate: {
				metric: metric.faultRate,
				threshold: FAULT_RATE_THRESHOLD,
				comparisonOperator: above,
				...sustained,
				alarmDescription: `More than ${FAULT_RATE_THRESHOLD * 100}% of requests returned a 5xx status.`,
			},
			P99Latency: {
				metric: metric.p99Latency,
				threshold: P99_LATENCY_THRESHOLD_MS,
				comparisonOperator: above,
				...sustained,
				alarmDescription: `p99 request latency is above ${P99_LATENCY_THRESHOLD_MS} ms.`,
			},
			UnimplementedHits: {
				metric: metric.unimplementedHits,
				threshold: 0,
				comparisonOperator: above,
				...immediate,
				alarmDescription: 'A request reached a rules path the engine does not implement yet.',
			},
			DatabaseErrors: {
				metric: metric.databaseErrors,
				threshold: 0,
				comparisonOperator: above,
				...immediate,
				alarmDescription: 'A Postgres query or connection failed.',
			},
			RunningTasks: {
				metric: metric.runningTasks,
				threshold: desiredCount,
				comparisonOperator: cloudwatch.ComparisonOperator.LESS_THAN_THRESHOLD,
				...sustained,
				// No data means Container Insights sees no running task.
				treatMissingData: cloudwatch.TreatMissingData.BREACHING,
				alarmDescription: `Fewer than ${desiredCount} ECS tasks are running.`,
			},
			AlbUnhealthyHosts: {
				metric: metric.albUnhealthyHosts,
				threshold: 0,
				comparisonOperator: above,
				...sustained,
				alarmDescription: 'The ALB reports an unhealthy ECS task.',
			},
			NlbUnhealthyHosts: {
				metric: metric.nlbUnhealthyHosts,
				threshold: 0,
				comparisonOperator: above,
				...sustained,
				alarmDescription: 'The NLB reports the ALB as unhealthy.',
			},
		};

		const notify = new cloudwatch_actions.SnsAction(topic);
		for (const [name, props] of Object.entries(alarms)) {
			const alarm = new cloudwatch.Alarm(this, `${name}Alarm`, {
				treatMissingData: cloudwatch.TreatMissingData.NOT_BREACHING,
				...props,
				alarmName: `${alarmNamePrefix}${name}`,
			});
			alarm.addAlarmAction(notify);
		}

		const graph = (title: string, left: cloudwatch.IMetric[]) =>
			new cloudwatch.GraphWidget({ title, left, width: DASHBOARD_WIDGET_WIDTH });
		new cloudwatch.Dashboard(this, 'MtgDashboard', {
			dashboardName: `mtg-server-${stage}`,
			widgets: [
				[
					graph('Requests', [metric.requests]),
					graph('5xx rate', [metric.faultRate]),
					graph('Latency (ms)', [metric.p50Latency, metric.p99Latency]),
				],
				[
					graph('Unimplemented hits', [metric.unimplementedHits]),
					graph('Database errors', [metric.databaseErrors]),
					graph('Version conflict retries', [metric.versionConflictRetries]),
				],
				[
					graph('Active games', [metric.activeGames]),
					graph('Running tasks', [metric.runningTasks]),
					graph('Unhealthy hosts', [metric.albUnhealthyHosts, metric.nlbUnhealthyHosts]),
				],
			],
		});

		return topic;
	}
}
