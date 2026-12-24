import * as cdk from 'aws-cdk-lib';
import * as codebuild from 'aws-cdk-lib/aws-codebuild';
import * as events from 'aws-cdk-lib/aws-events';
import * as events_targets from 'aws-cdk-lib/aws-events-targets';
import * as iam from 'aws-cdk-lib/aws-iam';
import * as pipelines from 'aws-cdk-lib/pipelines';
import { Construct } from 'constructs';
import { AlarmSubscribers } from './alarm-subscriptions';
import { MtgServerStack, StageName } from './infra-stack';

/** Monday, the day the epoch rolls over; 07:00 UTC leaves margin after the 00:00 UTC roll. */
const OS_PATCH_REBUILD_WEEK_DAY = 'MON';
const OS_PATCH_REBUILD_HOUR_UTC = '7';
const OS_PATCH_REBUILD_MINUTE = '0';

/** The CI workflow tests the Node 20 line, so the pipeline runs the same major version. */
const NODE_VERSION = '20.20.1';
const INSTALL_NODE_COMMANDS = [`n ${NODE_VERSION}`];

/** Stages the pipeline deploys, in order. */
export const PIPELINE_STAGES: readonly StageName[] = ['test', 'beta'];

/**
 * The CI workflow pins Rust 1.100.0, so the pipeline tests with the same compiler. The image
 * comes from the ECR Public mirror of Docker Hub, which has no anonymous pull limit for CodeBuild.
 */
const RUST_IMAGE = 'public.ecr.aws/docker/library/rust:1.100.0-bookworm';
/** `./gradlew assemble` needs a JDK, and the Rust image has none. */
const INSTALL_JDK_COMMANDS = [
	'apt-get update',
	'apt-get install -y --no-install-recommends openjdk-17-jdk-headless',
];
/** The pipeline does not wait for the GitHub Actions run, so the Rust tests run here before the first deploy. */
const RUST_TEST_COMMANDS = ['cargo test -p mtg-server --locked'];

/**
 * Generates the Rust server SDK and the TypeScript client from the Smithy model.
 * The GitHub source artifact is a zip with no submodules, so smithy-rs is cloned at the
 * release tag that `.gitmodules` names.
 * A Gradle daemon keeps its 2 GB heap (`gradle.properties`) after the build ends.
 * With that heap still resident, the synth box runs out of memory during the jest run.
 */
const GENERATE_SDK_COMMANDS = [
	'SMITHY_RS_TAG=$(git config -f .gitmodules --get submodule.smithy-rs.branch)',
	'git clone --depth 1 --branch "$SMITHY_RS_TAG" https://github.com/smithy-lang/smithy-rs.git smithy-rs',
	'./gradlew assemble --no-daemon',
];
/**
 * The image of every stage ships the trained bot's model. A model that does not load leaves the
 * server running with the bot turned off, and the integration tests pass against such a server
 * unless this is set.
 */
const EXPECT_BOT_OPPONENT = 'EXPECT_BOT_OPPONENT=1';
/** Each ts-jest worker type-checks a full CDK app, so the 7 GB synth box runs two at a time. */
const INFRA_TEST_COMMAND = 'npm test -- --maxWorkers=2';

export interface MtgPipelineStackProps extends cdk.StackProps, AlarmSubscribers {
	readonly githubOwner: string;
	readonly githubRepo: string;
	readonly githubBranch?: string;
	/** Name of the Secrets Manager secret holding the GitHub OAuth token (plaintext). */
	readonly githubTokenSecretName: string;
	/**
	 * Secrets Manager version of the GitHub token. CloudFormation reads the secret only when it
	 * updates the source action, so naming the new version after a rotation is what makes the
	 * pipeline pick up the new token. Without it the pipeline reads the current version.
	 */
	readonly githubTokenSecretVersionId?: string;
	/** `YYYY-MM-DD` build arg that moves the container asset hash weekly. See `os-patch-epoch.ts`. */
	readonly osPatchEpoch: string;
}

/** CDK Pipelines self-mutating pipeline: source → build → deploy. */
export class MtgPipelineStack extends cdk.Stack {
	constructor(scope: Construct, id: string, props: MtgPipelineStackProps) {
		super(scope, id, props);

		const source = pipelines.CodePipelineSource.gitHub(
			`${props.githubOwner}/${props.githubRepo}`,
			props.githubBranch ?? 'main',
			{
				authentication: cdk.SecretValue.secretsManager(props.githubTokenSecretName, {
					versionId: props.githubTokenSecretVersionId,
				}),
			},
		);

		const pipeline = new pipelines.CodePipeline(this, 'Pipeline', {
			pipelineName: 'MtgServerPipeline',
			synth: new pipelines.ShellStep('Synth', {
				input: source,
				installCommands: INSTALL_NODE_COMMANDS,
				commands: [
					...GENERATE_SDK_COMMANDS,
					'cd infra',
					'npm ci',
					INFRA_TEST_COMMAND,
					'npx cdk synth',
				],
				primaryOutputDirectory: 'infra/cdk.out',
			}),
			dockerEnabledForSelfMutation: true,
			codeBuildDefaults: {
				buildEnvironment: {
					computeType: codebuild.ComputeType.MEDIUM,
					privileged: true, // needed for Docker builds
				},
			},
		});

		const rustTests = new pipelines.CodeBuildStep('RustTests', {
			input: source,
			installCommands: INSTALL_JDK_COMMANDS,
			commands: [...GENERATE_SDK_COMMANDS, ...RUST_TEST_COMMANDS],
			buildEnvironment: {
				buildImage: codebuild.LinuxBuildImage.fromDockerRegistry(RUST_IMAGE),
				computeType: codebuild.ComputeType.LARGE,
			},
		});

		for (const [index, stage] of PIPELINE_STAGES.entries()) {
			const appStage = new MtgServerStage(this, `Deploy-${stage}`, {
				stage,
				osPatchEpoch: props.osPatchEpoch,
				alarmEmail: props.alarmEmail,
				alarmHttpsEndpoint: props.alarmHttpsEndpoint,
				env: props.env,
			});

			pipeline.addStage(appStage, {
				pre: index === 0 ? [rustTests] : [],
				post: [
					new pipelines.CodeBuildStep(`IntegTest-${stage}`, {
						input: source,
						envFromCfnOutputs: {
							API_URL: appStage.apiUrl,
							INTEG_TEST_API_KEY_ID: appStage.integTestApiKeyId,
						},
						rolePolicyStatements: [
							new iam.PolicyStatement({
								actions: ['apigateway:GET'],
								resources: [
									`arn:${this.partition}:apigateway:${appStage.region ?? this.region}::/apikeys/*`,
								],
							}),
						],
						installCommands: INSTALL_NODE_COMMANDS,
						commands: [
							...GENERATE_SDK_COMMANDS,
							'INTEG_TEST_API_KEY=$(aws apigateway get-api-key --api-key "$INTEG_TEST_API_KEY_ID" --include-value --query value --output text)',
							'cd integration-tests',
							'npm ci',
							`API_URL="$API_URL" INTEG_TEST_API_KEY="$INTEG_TEST_API_KEY" ${EXPECT_BOT_OPPONENT} npm test`,
						],
					}),
				],
			});
		}

		// `pipeline.pipeline` throws until the pipeline is built, and building it seals the
		// stage list, so this has to sit after the last addStage call.
		pipeline.buildPipeline();

		// Weekly rebuild so the image picks up the Debian patches released since the last one.
		// The epoch build arg is what makes the rerun produce a new asset instead of a cache hit.
		new events.Rule(this, 'WeeklyOsPatchRebuild', {
			description: 'Weekly container rebuild to pick up Debian OS package patches',
			schedule: events.Schedule.cron({
				minute: OS_PATCH_REBUILD_MINUTE,
				hour: OS_PATCH_REBUILD_HOUR_UTC,
				weekDay: OS_PATCH_REBUILD_WEEK_DAY,
			}),
			targets: [new events_targets.CodePipeline(pipeline.pipeline)],
		});
	}
}

interface MtgServerStageProps extends cdk.StageProps, AlarmSubscribers {
	readonly stage: StageName;
	readonly osPatchEpoch: string;
}

class MtgServerStage extends cdk.Stage {
	public readonly apiUrl: cdk.CfnOutput;
	public readonly integTestApiKeyId: cdk.CfnOutput;

	constructor(scope: Construct, id: string, props: MtgServerStageProps) {
		super(scope, id, props);

		const stack = new MtgServerStack(this, `MtgServer-${props.stage}`, {
			stage: props.stage,
			osPatchEpoch: props.osPatchEpoch,
			alarmEmail: props.alarmEmail,
			alarmHttpsEndpoint: props.alarmHttpsEndpoint,
		});

		this.apiUrl = new cdk.CfnOutput(stack, 'IntegApiUrl', { value: stack.api.url });
		this.integTestApiKeyId = new cdk.CfnOutput(stack, 'IntegTestKeyId', {
			value: stack.integTestApiKey.keyId,
		});
	}
}
