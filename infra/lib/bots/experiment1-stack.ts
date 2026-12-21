import * as cdk from 'aws-cdk-lib';
import * as ec2 from 'aws-cdk-lib/aws-ec2';
import * as ecr from 'aws-cdk-lib/aws-ecr';
import * as logs from 'aws-cdk-lib/aws-logs';
import * as s3 from 'aws-cdk-lib/aws-s3';
import * as ssm from 'aws-cdk-lib/aws-ssm';
import { Construct } from 'constructs';
import { Experiment1Context } from './experiment1-context';
import {
	AmiKind,
	DATA_TAG_KEY,
	DATA_TAG_VALUES,
	DLAMI_X86_SSM_PARAMETER,
	ECR_KEEP_IMAGES,
	ECR_REPOSITORIES,
	EcrRepositoryKey,
	FleetRole,
	FLEETS,
	IDLE_INFER_ENDPOINT,
	IDLE_RUN,
	LIFECYCLE_DAYS,
	LOG_RETENTION,
	NAMES,
	NETWORK,
	NetworkParameter,
	SSM_PARAMETERS,
	TAGS,
	Workload,
} from './experiment1-config';
import { HostRoles } from './host-roles';
import { hostUserData } from './host-user-data';
import { INITIAL_SPEND_STATE } from './lambda/spend-accumulator';
import { SpendGuard } from './spend-guard';
import { SpotFleet } from './spot-fleet';

/** us-east-2 is in the commercial partition. */
const AWS_URL_SUFFIX = 'amazonaws.com';
const WORKLOADS: readonly Workload[] = ['learner', 'infer', 'actor'];

export interface Experiment1StackProps extends cdk.StackProps, Experiment1Context {}

/**
 * Experiment 1 of the bot training plan: one Spot L4 host for the learner and inference, one
 * Spot L40S host for the Step 2 benchmark, and Spot Graviton actors, all in one zone of
 * us-east-2. Nothing accepts traffic from the internet. Operators reach hosts through Session
 * Manager, and `run.py` scales the groups from 0.
 */
export class Experiment1Stack extends cdk.Stack {
	private readonly zone: string;

	constructor(scope: Construct, id: string, props: Experiment1StackProps) {
		super(scope, id, props);
		this.zone = props.availabilityZone;

		for (const [key, value] of Object.entries(TAGS)) {
			cdk.Tags.of(this).add(key, value);
		}

		// The private subnet has no default route in the template. `run.py` adds one to a NAT
		// gateway for the length of a run (see `NAT` in experiment1-config.ts). CDK calls a
		// subnet with no NAT gateway route "isolated".
		const vpc = new ec2.Vpc(this, 'Vpc', {
			ipAddresses: ec2.IpAddresses.cidr(NETWORK.vpcCidr),
			availabilityZones: [this.zone],
			natGateways: 0,
			subnetConfiguration: [
				{
					name: NETWORK.publicSubnetName,
					subnetType: ec2.SubnetType.PUBLIC,
					cidrMask: NETWORK.subnetCidrMask,
					mapPublicIpOnLaunch: true,
				},
				{
					name: NETWORK.privateSubnetName,
					subnetType: ec2.SubnetType.PRIVATE_ISOLATED,
					cidrMask: NETWORK.subnetCidrMask,
				},
			],
			gatewayEndpoints: { S3: { service: ec2.GatewayVpcEndpointAwsService.S3 } },
			restrictDefaultSecurityGroup: true,
		});
		const subnets: ec2.SubnetSelection = { subnetType: ec2.SubnetType.PRIVATE_ISOLATED };
		const network = {
			public_subnet_id: vpc.publicSubnets[0].subnetId,
			private_route_table_id: vpc.isolatedSubnets[0].routeTable.routeTableId,
		} as const satisfies NetworkParameter;

		const actorSecurityGroup = this.securityGroup(
			'ActorSecurityGroup',
			vpc,
			NAMES.actorSecurityGroup,
		);
		const gpuSecurityGroup = this.securityGroup('GpuSecurityGroup', vpc, NAMES.gpuSecurityGroup);
		gpuSecurityGroup.addIngressRule(
			actorSecurityGroup,
			ec2.Port.tcp(NETWORK.inferPort),
			'Actors call the inference service',
		);
		actorSecurityGroup.addEgressRule(
			gpuSecurityGroup,
			ec2.Port.tcp(NETWORK.inferPort),
			'Actors call the inference service',
		);

		const bucket = new s3.Bucket(this, 'Bucket', {
			bucketName: NAMES.bucket,
			blockPublicAccess: s3.BlockPublicAccess.BLOCK_ALL,
			encryption: s3.BucketEncryption.S3_MANAGED,
			enforceSSL: true,
			versioned: true,
			removalPolicy: cdk.RemovalPolicy.RETAIN,
			lifecycleRules: [
				{
					id: 'expire-shards',
					tagFilters: { [DATA_TAG_KEY]: DATA_TAG_VALUES.shard },
					expiration: cdk.Duration.days(LIFECYCLE_DAYS.shardExpiration),
				},
				{
					id: 'episodes-to-infrequent-access',
					tagFilters: { [DATA_TAG_KEY]: DATA_TAG_VALUES.episode },
					transitions: [
						{
							storageClass: s3.StorageClass.INFREQUENT_ACCESS,
							transitionAfter: cdk.Duration.days(LIFECYCLE_DAYS.episodeInfrequentAccess),
						},
					],
				},
				{
					id: 'expire-noncurrent-versions',
					noncurrentVersionExpiration: cdk.Duration.days(LIFECYCLE_DAYS.noncurrentExpiration),
					abortIncompleteMultipartUploadAfter: cdk.Duration.days(
						LIFECYCLE_DAYS.abortMultipartUpload,
					),
				},
				{ id: 'remove-expired-delete-markers', expiredObjectDeleteMarker: true },
			],
		});

		const repositories = mapRecord(
			ECR_REPOSITORIES,
			(key, repositoryName) =>
				new ecr.Repository(this, `${pascal(key)}Repository`, {
					repositoryName,
					imageTagMutability: ecr.TagMutability.IMMUTABLE,
					imageScanOnPush: true,
					lifecycleRules: [{ maxImageCount: ECR_KEEP_IMAGES }],
					removalPolicy: cdk.RemovalPolicy.RETAIN,
				}),
		) satisfies Record<EcrRepositoryKey, ecr.Repository>;

		const logGroups = Object.fromEntries(
			WORKLOADS.map((workload) => [
				workload,
				new logs.LogGroup(this, `${pascal(workload)}Logs`, {
					logGroupName: `${NAMES.logGroupPrefix}/${workload}`,
					retention: LOG_RETENTION,
					removalPolicy: cdk.RemovalPolicy.DESTROY,
				}),
			]),
		) as Record<Workload, logs.LogGroup>;
		new logs.LogGroup(this, 'ProgressLogs', {
			logGroupName: NAMES.progressLogGroup,
			retention: LOG_RETENTION,
			removalPolicy: cdk.RemovalPolicy.DESTROY,
		});

		const runParameter = new ssm.StringParameter(this, 'RunParameter', {
			parameterName: SSM_PARAMETERS.run,
			description: 'The run that hosts start. run.py writes it before it scales the groups.',
			stringValue: JSON.stringify(IDLE_RUN),
		});
		const inferEndpointParameter = new ssm.StringParameter(this, 'InferEndpointParameter', {
			parameterName: SSM_PARAMETERS.inferEndpoint,
			description: 'Private address of the inference service. The GPU host writes it at boot.',
			stringValue: IDLE_INFER_ENDPOINT,
		});
		const spendStateParameter = new ssm.StringParameter(this, 'SpendMeterStateParameter', {
			parameterName: SSM_PARAMETERS.spendMeterState,
			description: 'Running total of the spend meter.',
			stringValue: JSON.stringify(INITIAL_SPEND_STATE),
		});

		new ssm.StringParameter(this, 'NetworkParameter', {
			parameterName: SSM_PARAMETERS.network,
			description: 'The subnet run.py puts the NAT gateway in and the route table it points at it.',
			stringValue: cdk.Stack.of(this).toJsonString(network),
		});

		const hostRoles = new HostRoles(this, 'HostRoles', {
			bucket,
			repositories,
			logGroups,
			runParameter,
			inferEndpointParameter,
		});

		const machineImages = {
			dlamiX86: ec2.MachineImage.fromSsmParameter(DLAMI_X86_SSM_PARAMETER, {
				os: ec2.OperatingSystemType.LINUX,
			}),
			al2023Arm64: ec2.MachineImage.latestAmazonLinux2023({
				cpuType: ec2.AmazonLinuxCpuType.ARM_64,
			}),
		} as const satisfies Record<AmiKind, ec2.IMachineImage>;

		const securityGroups = { gpu: gpuSecurityGroup, actor: actorSecurityGroup } as const;
		const hostValues = {
			region: this.region,
			bucket: NAMES.bucket,
			registry: `${this.account}.dkr.ecr.${this.region}.${AWS_URL_SUFFIX}`,
			runParameter: SSM_PARAMETERS.run,
			inferParameter: SSM_PARAMETERS.inferEndpoint,
			logGroupPrefix: NAMES.logGroupPrefix,
			inferPort: NETWORK.inferPort,
			repoCpu: ECR_REPOSITORIES.cpu,
			repoGpu: ECR_REPOSITORIES.gpu,
			repoLearner: ECR_REPOSITORIES.learner,
		};

		for (const [role, spec] of Object.entries(FLEETS) as [
			FleetRole,
			(typeof FLEETS)[FleetRole],
		][]) {
			new SpotFleet(this, `${pascal(role)}Fleet`, {
				role,
				spec,
				vpc,
				subnets,
				securityGroup: securityGroups[spec.profile],
				instanceRole: hostRoles.roles[spec.profile],
				machineImage: machineImages[spec.ami],
				userData: hostUserData(spec, hostValues),
				onDemand: spec.profile === 'gpu' && props.onDemandGpu,
			});
		}

		new SpendGuard(this, 'SpendGuard', {
			region: this.region,
			costTagActive: props.costTagActive,
			spendStateParameter,
			privateRouteTableId: network.private_route_table_id,
		});
	}

	/**
	 * The zone comes from context, so synth needs no AWS call. Without this, CDK looks up the
	 * account's zones to check the VPC's zone, and that lookup needs credentials.
	 */
	override get availabilityZones(): string[] {
		return [this.zone];
	}

	/** Allows HTTPS out to AWS endpoints and nothing in. */
	private securityGroup(id: string, vpc: ec2.IVpc, securityGroupName: string): ec2.SecurityGroup {
		const group = new ec2.SecurityGroup(this, id, {
			vpc,
			securityGroupName,
			description: `${securityGroupName}: no inbound from the internet, HTTPS out`,
			allowAllOutbound: false,
		});
		group.addEgressRule(
			ec2.Peer.anyIpv4(),
			ec2.Port.tcp(NETWORK.httpsPort),
			'AWS endpoints over HTTPS',
		);
		return group;
	}
}

function pascal(name: string): string {
	return name.charAt(0).toUpperCase() + name.slice(1);
}

function mapRecord<K extends string, V, R>(
	record: Readonly<Record<K, V>>,
	map: (key: K, value: V) => R,
): Record<K, R> {
	return Object.fromEntries(
		(Object.entries(record) as [K, V][]).map(([key, value]) => [key, map(key, value)]),
	) as Record<K, R>;
}
