import * as cdk from 'aws-cdk-lib';
import * as logs from 'aws-cdk-lib/aws-logs';

/** Experiment 1 runs in one account and Region, away from the mtg-server stacks in us-east-1. */
export const EXPERIMENT1_ENV = {
	account: '990343867959',
	region: 'us-east-2',
} as const satisfies Required<Pick<cdk.Environment, 'account' | 'region'>>;

export const EXPERIMENT1_STACK_NAME = 'MtgBotsExperiment1';

export const TAGS = {
	project: 'mtg-bots',
	experiment: '1',
} as const satisfies Record<string, string>;

export const TAG_KEYS = {
	project: 'project',
	experiment: 'experiment',
	role: 'mtg-bots-role',
} as const satisfies Record<string, string>;

export const CONTEXT_KEYS = {
	availabilityZone: 'az',
	onDemandGpu: 'onDemandGpu',
	costTagActive: 'costTagActive',
} as const satisfies Record<string, string>;

export const NAMES = {
	bucket: `mtg-bots-${EXPERIMENT1_ENV.account}-${EXPERIMENT1_ENV.region}`,
	budgetPrefix: 'mtg-bots-exp1',
	budgetTopic: 'mtg-bots-budget',
	stopTopic: 'mtg-bots-budget-stop',
	stopPolicyPrefix: 'mtg-bots-exp1-budget-stop',
	gpuSecurityGroup: 'bots-gpu',
	actorSecurityGroup: 'bots-actor',
	killSwitchFunction: 'mtg-bots-exp1-kill-switch',
	spendMeterFunction: 'mtg-bots-exp1-spend-meter',
	natReaperFunction: 'mtg-bots-exp1-nat-reaper',
	spendAlarm: 'mtg-bots-exp1-estimated-spend',
	logGroupPrefix: '/mtg-bots/exp1',
	/** `run.py watch` writes one EMF record here every 15 minutes of a training step. */
	progressLogGroup: '/mtg-bots/exp1/progress',
} as const satisfies Record<string, string>;

export const SSM_PARAMETERS = {
	run: '/mtg-bots/exp1/run',
	inferEndpoint: '/mtg-bots/exp1/infer-endpoint',
	spendMeterState: '/mtg-bots/exp1/spend-meter',
	network: '/mtg-bots/exp1/network',
} as const satisfies Record<string, string>;

/**
 * The value `run.py` replaces to start a run. Hosts start no workload while `run_id` is `none`.
 * CloudFormation writes this value only on create or when it changes here, so a redeploy
 * leaves a live run untouched.
 */
export const IDLE_RUN = {
	run_id: 'none',
	image_tag: 'none',
	learner_args: [],
	infer_args: [],
	actor_args: [],
} as const;

export const IDLE_INFER_ENDPOINT = 'none';

export const ECR_REPOSITORIES = {
	cpu: 'mtg-bot-cpu',
	gpu: 'mtg-bot-gpu',
	learner: 'mtg-learner',
} as const satisfies Record<string, string>;
export type EcrRepositoryKey = keyof typeof ECR_REPOSITORIES;

export const ECR_KEEP_IMAGES = 10;

export const NETWORK = {
	vpcCidr: '10.42.0.0/16',
	subnetCidrMask: 24,
	inferPort: 50051,
	httpsPort: 443,
	publicSubnetName: 'public',
	privateSubnetName: 'private',
} as const satisfies Record<string, string | number>;

/**
 * The account turns on VPC Block Public Access in us-east-2 in `block-ingress` mode, which drops
 * internet gateway traffic for an instance with a public IPv4 address. Hosts run in the private
 * subnet and reach the internet through a NAT gateway in the public subnet, which that mode
 * allows. `run.py` creates the NAT gateway before a step launches hosts and deletes it after the
 * fleet is at 0, so it bills only during runs.
 *
 * - `run.py` and the reaper find the NAT gateway and its Elastic IP by the project tag.
 * - `run.py` tags the Elastic IP with the time it allocated it, so the reaper leaves an address
 *   alone in the seconds before `run.py` attaches it to a new NAT gateway.
 * - The reaper deletes a NAT gateway older than `reapAfterMinutes` while every project Auto
 *   Scaling group is at 0, which covers a `run.py` that died before it could clean up.
 */
/** The JSON value of `/mtg-bots/exp1/network`, which `run.py` reads. */
export interface NetworkParameter {
	readonly public_subnet_id: string;
	readonly private_route_table_id: string;
}

export const NAT = {
	allocatedAtTagKey: 'mtg-bots-allocated-at',
	reapAfterMinutes: 30,
	reaperScheduleMinutes: 15,
} as const satisfies Record<string, string | number>;

/**
 * An S3 lifecycle prefix filter has no wildcard, so it cannot match `runs/<run-id>/shards/`.
 * Actors tag each object with this key instead, and the actor role may only put shards and
 * episodes that carry the matching value.
 */
export const DATA_TAG_KEY = 'mtg-bots-data';
export const DATA_TAG_VALUES = {
	shard: 'shard',
	episode: 'episode',
	ladder: 'ladder',
	progress: 'progress',
} as const satisfies Record<string, string>;

export const LIFECYCLE_DAYS = {
	shardExpiration: 2,
	noncurrentExpiration: 1,
	episodeInfrequentAccess: 30,
	abortMultipartUpload: 1,
} as const satisfies Record<string, number>;

export const BUCKET_PREFIXES = {
	runs: 'runs',
	bench: 'bench',
	parity: 'parity',
} as const satisfies Record<string, string>;

export const LOG_RETENTION = logs.RetentionDays.TWO_WEEKS;

export type FleetRole = 'gpu' | 'benchL40s' | 'actors';
export type InstanceProfileKind = 'gpu' | 'actor';
export type AmiKind = 'dlamiX86' | 'al2023Arm64';

export interface FleetSpec {
	readonly asgName: string;
	/**
	 * The types the group may launch, cheapest On-Demand price first. Spot launches pick from all of
	 * them with the price-capacity-optimized strategy. On-Demand launches try them in this order.
	 */
	readonly instanceTypes: readonly string[];
	readonly maxCapacity: number;
	readonly rootVolumeGb: number;
	readonly ami: AmiKind;
	readonly profile: InstanceProfileKind;
	/**
	 * Containers this host starts at boot. Each one reads the run from `/mtg-bots/exp1/run` and
	 * exits at once while no run is set.
	 */
	readonly workloads: readonly Workload[];
	/** The GPU host publishes its inference endpoint for the actors. */
	readonly publishesInferEndpoint: boolean;
	/** The host syncs local checkpoints to S3 every 15 seconds and on a Spot notice. */
	readonly syncsCheckpoints: boolean;
}

export type Workload = 'learner' | 'infer' | 'actor';

/** Actors run one process per core of a `c8g.4xlarge`. */
export const ACTOR_PROCESSES_PER_HOST = 16;

/**
 * The GPU hosts hold the Deep Learning AMI's files, the Docker images (about 6 GB) and the
 * checkpoints on one root volume. The learner keeps about 2 GB of checkpoints on disk, and only
 * after S3 holds the rest. When the push to S3 fails, every checkpoint stays on disk at about
 * 145 MB for each full one.
 */
export const GPU_ROOT_VOLUME_GB = 200;

export const FLEETS = {
	gpu: {
		asgName: 'mtg-bots-exp1-gpu',
		// The learner and the inference service share one GPU, and a 1,024-row minibatch of 173
		// tokens holds 16 GB of fp32 activations, so every type has a 24 GB GPU. Every type also has
		// at least 32 GiB of host memory and 8 vCPUs, which the spec sized for the g6.2xlarge.
		// The g6.xlarge is left out: it has 16 GiB and 4 vCPUs, and no measurement shows the learner
		// and the inference service fit in that.
		instanceTypes: ['g6.2xlarge', 'g5.2xlarge', 'g6.4xlarge', 'g5.4xlarge'],
		maxCapacity: 1,
		rootVolumeGb: GPU_ROOT_VOLUME_GB,
		ami: 'dlamiX86',
		profile: 'gpu',
		workloads: ['learner', 'infer'],
		publishesInferEndpoint: true,
		syncsCheckpoints: true,
	},
	benchL40s: {
		asgName: 'mtg-bots-exp1-bench-l40s',
		instanceTypes: ['g6e.xlarge', 'g6e.2xlarge'],
		maxCapacity: 1,
		rootVolumeGb: GPU_ROOT_VOLUME_GB,
		ami: 'dlamiX86',
		profile: 'gpu',
		workloads: [],
		publishesInferEndpoint: false,
		syncsCheckpoints: false,
	},
	actors: {
		asgName: 'mtg-bots-exp1-actors',
		instanceTypes: ['c8g.4xlarge'],
		maxCapacity: 2,
		rootVolumeGb: 30,
		ami: 'al2023Arm64',
		profile: 'actor',
		workloads: ['actor'],
		publishesInferEndpoint: false,
		syncsCheckpoints: false,
	},
} as const satisfies Record<FleetRole, FleetSpec>;

/** The spec marks this path unverified. `EXPERIMENT-1-DEPLOY.md` checks it before deploy. */
export const DLAMI_X86_SSM_PARAMETER =
	'/aws/service/deeplearning/ami/x86_64/base-oss-nvidia-driver-gpu-amazon-linux-2023/latest/ami-id';

/**
 * A container reaches IMDS through the Docker bridge, which adds one network hop. With the
 * default limit of 1 the container gets no IMDSv2 token, so it has no role credentials and
 * cannot poll the Spot notice.
 */
export const IMDS_HOP_LIMIT = 2;

export const BUDGET = {
	limitUsd: 500,
	notificationThresholdsUsd: [125, 250, 375],
	stopThresholdUsd: 500,
	/** An annual budget from this date does not reset at the January 1 month boundary. */
	startDate: '2026-12-01',
	email: 'ifish@amazon.com',
	/** Roles the $500 budget action denies new instances to. Isengard names the Admin role `Admin`. */
	stopTargetRoles: ['Admin'],
} as const;

/**
 * A change to a budget's amounts, or to the stop policy's description, makes CloudFormation replace
 * the resource. It makes the replacement before it deletes the old resource, so a fixed name fails
 * with "already exists". With the amount in the name, a new amount gives a new name.
 */
export const SPEND_GUARD_NAMES = {
	budget: `${NAMES.budgetPrefix}-${BUDGET.limitUsd}usd`,
	stopPolicy: `${NAMES.stopPolicyPrefix}-${BUDGET.stopThresholdUsd}usd`,
} as const satisfies Record<string, string>;

/** Budgets data lags 8 to 24 hours, so this meter is the guard that binds first. */
export const SPEND_METER = {
	namespace: 'MtgBots',
	metricName: 'EstimatedSpend',
	alarmThresholdUsd: 490,
	scheduleMinutes: 15,
} as const;

/** Actions the $500 budget action denies to the stop target roles. */
export const STOP_DENIED_ACTIONS = [
	'ec2:RunInstances',
	'ec2:StartInstances',
	'ec2:RequestSpotInstances',
	'ec2:CreateFleet',
	'ec2:CreateNatGateway',
	'ec2:AllocateAddress',
	'autoscaling:SetDesiredCapacity',
	'autoscaling:UpdateAutoScalingGroup',
	'autoscaling:CreateAutoScalingGroup',
] as const;
