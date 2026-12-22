import * as ecr from 'aws-cdk-lib/aws-ecr';
import * as iam from 'aws-cdk-lib/aws-iam';
import * as logs from 'aws-cdk-lib/aws-logs';
import * as s3 from 'aws-cdk-lib/aws-s3';
import * as ssm from 'aws-cdk-lib/aws-ssm';
import { Construct } from 'constructs';
import {
	BUCKET_PREFIXES,
	DATA_TAG_KEY,
	DATA_TAG_VALUES,
	EcrRepositoryKey,
	InstanceProfileKind,
	Workload,
} from './experiment1-config';

const EC2_PRINCIPAL = 'ec2.amazonaws.com';

/** The minimum an instance needs for Session Manager shells, from the Session Manager guide. */
const SESSION_MANAGER_ACTIONS = [
	'ssm:UpdateInstanceInformation',
	'ssmmessages:CreateControlChannel',
	'ssmmessages:CreateDataChannel',
	'ssmmessages:OpenControlChannel',
	'ssmmessages:OpenDataChannel',
];

/** A put that carries an object tag also needs `s3:PutObjectTagging`. */
const TAGGED_PUT_ACTIONS = ['s3:PutObject', 's3:PutObjectTagging'];

/** The tags a host may put. `run.py` writes the progress records with the operator's role. */
type DataTag = Exclude<keyof typeof DATA_TAG_VALUES, 'progress'>;

/** Keys under `runs/<run-id>/`. `*` matches the run id. */
const RUN_KEYS = {
	shards: `${BUCKET_PREFIXES.runs}/*/shards/*`,
	episodes: `${BUCKET_PREFIXES.runs}/*/episodes/*`,
	ladder: `${BUCKET_PREFIXES.runs}/*/ladder/*`,
	checkpoints: `${BUCKET_PREFIXES.runs}/*/checkpoints/*`,
	config: `${BUCKET_PREFIXES.runs}/*/config.json`,
} as const satisfies Record<string, string>;

const TAGGED_RUN_KEYS = {
	shard: RUN_KEYS.shards,
	episode: RUN_KEYS.episodes,
	ladder: RUN_KEYS.ladder,
} as const satisfies Record<DataTag, string>;

export interface HostRolesProps {
	readonly bucket: s3.IBucket;
	readonly repositories: Readonly<Record<EcrRepositoryKey, ecr.IRepository>>;
	readonly logGroups: Readonly<Record<Workload, logs.ILogGroup>>;
	readonly runParameter: ssm.IStringParameter;
	readonly inferEndpointParameter: ssm.IStringParameter;
}

/**
 * One instance role per host kind, each limited to the S3 keys, images, log groups and
 * parameters that host uses. Section 4 of the Experiment 1 spec lists the grants.
 */
export class HostRoles extends Construct {
	public readonly roles: Readonly<Record<InstanceProfileKind, iam.Role>>;

	constructor(scope: Construct, id: string, props: HostRolesProps) {
		super(scope, id);
		const { bucket } = props;

		const gpu = this.baseRole('Gpu', props);
		props.repositories.gpu.grantPull(gpu);
		props.repositories.learner.grantPull(gpu);
		props.logGroups.learner.grantWrite(gpu);
		props.logGroups.infer.grantWrite(gpu);
		props.inferEndpointParameter.grantWrite(gpu);
		gpu.addToPolicy(
			new iam.PolicyStatement({
				actions: ['s3:GetObject'],
				resources: [
					RUN_KEYS.shards,
					RUN_KEYS.checkpoints,
					RUN_KEYS.config,
					`${BUCKET_PREFIXES.parity}/*`,
				].map((key) => bucket.arnForObjects(key)),
			}),
		);
		gpu.addToPolicy(
			new iam.PolicyStatement({
				actions: ['s3:PutObject'],
				resources: [RUN_KEYS.checkpoints, RUN_KEYS.config, `${BUCKET_PREFIXES.bench}/*`].map(
					(key) => bucket.arnForObjects(key),
				),
			}),
		);
		gpu.addToPolicy(
			new iam.PolicyStatement({
				actions: ['s3:ListBucket'],
				resources: [bucket.bucketArn],
				conditions: { StringLike: { 's3:prefix': [`${BUCKET_PREFIXES.runs}/*`] } },
			}),
		);

		const actor = this.baseRole('Actor', props);
		props.repositories.cpu.grantPull(actor);
		props.logGroups.actor.grantWrite(actor);
		actor.addToPolicy(
			new iam.PolicyStatement({
				actions: ['s3:GetObject'],
				resources: [bucket.arnForObjects(RUN_KEYS.checkpoints)],
			}),
		);
		// S3 answers a get of a missing key with 403 unless the caller may list that key. Actors
		// read latest.json before the learner writes one, and must see it as missing.
		actor.addToPolicy(
			new iam.PolicyStatement({
				actions: ['s3:ListBucket'],
				resources: [bucket.bucketArn],
				conditions: { StringLike: { 's3:prefix': [RUN_KEYS.checkpoints] } },
			}),
		);
		actor.addToPolicy(
			new iam.PolicyStatement({
				actions: ['s3:PutObject'],
				resources: [bucket.arnForObjects(`${BUCKET_PREFIXES.bench}/*`)],
			}),
		);
		for (const [tag, key] of Object.entries(TAGGED_RUN_KEYS) as [DataTag, string][]) {
			actor.addToPolicy(
				new iam.PolicyStatement({
					actions: TAGGED_PUT_ACTIONS,
					resources: [bucket.arnForObjects(key)],
					conditions: {
						StringEquals: { [`s3:RequestObjectTag/${DATA_TAG_KEY}`]: DATA_TAG_VALUES[tag] },
						'ForAllValues:StringEquals': { 's3:RequestObjectTagKeys': [DATA_TAG_KEY] },
					},
				}),
			);
		}

		this.roles = { gpu, actor };
	}

	private baseRole(id: string, props: HostRolesProps): iam.Role {
		const role = new iam.Role(this, id, {
			assumedBy: new iam.ServicePrincipal(EC2_PRINCIPAL),
		});
		role.addToPolicy(
			new iam.PolicyStatement({ actions: SESSION_MANAGER_ACTIONS, resources: ['*'] }),
		);
		props.runParameter.grantRead(role);
		props.inferEndpointParameter.grantRead(role);
		return role;
	}
}
