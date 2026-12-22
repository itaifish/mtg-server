import * as ec2 from 'aws-cdk-lib/aws-ec2';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { ACTOR_PROCESSES_PER_HOST, FleetSpec, Workload } from './experiment1-config';
import { renderTemplate } from './render-template';

const HOST_FILES_DIR = join(__dirname, 'host');
const BIN_DIR = '/usr/local/bin';
const UNIT_DIR = '/etc/systemd/system';
const EXECUTABLE_MODE = '0755';
const UNIT_MODE = '0644';
/** A heredoc delimiter that no host file contains. */
const HEREDOC_END = 'MTG_BOTS_HOST_FILE_END';

export const DATA_DIR = '/var/lib/mtg-bots';

/** Seconds and minutes the host scripts and units wait. */
export const HOST_TIMINGS = {
	spotPollSeconds: 5,
	/** Docker sends SIGKILL after this, well inside the 2-minute Spot notice. */
	stopSeconds: 60,
	stopTimeoutSeconds: 90,
	restartSeconds: 30,
	checkpointSyncSeconds: 15,
} as const satisfies Record<string, number>;

interface HostFile {
	readonly source: string;
	readonly target: string;
	readonly mode: string;
}

function script(source: string, name: string): HostFile {
	return { source, target: `${BIN_DIR}/${name}`, mode: EXECUTABLE_MODE };
}

function unit(name: string): HostFile {
	return { source: name, target: `${UNIT_DIR}/${name}`, mode: UNIT_MODE };
}

const HOST_FILES = {
	container: script('mtg-bots-container.sh', 'mtg-bots-container'),
	spotWatch: script('mtg-bots-spot-watch.sh', 'mtg-bots-spot-watch'),
	spotWatchUnit: unit('mtg-bots-spot-watch.service'),
	checkpointSync: script('mtg-bots-checkpoint-sync.sh', 'mtg-bots-checkpoint-sync'),
	checkpointSyncUnit: unit('mtg-bots-checkpoint-sync.service'),
	checkpointSyncTimer: unit('mtg-bots-checkpoint-sync.timer'),
	publishEndpoint: script('mtg-bots-publish-endpoint.sh', 'mtg-bots-publish-endpoint'),
	publishEndpointUnit: unit('mtg-bots-publish-endpoint.service'),
	learnerUnit: unit('mtg-bots-learner.service'),
	inferUnit: unit('mtg-bots-infer.service'),
	actorUnit: unit('mtg-bots-actor@.service'),
} as const satisfies Record<string, HostFile>;

const WORKLOAD_UNITS = {
	learner: { file: HOST_FILES.learnerUnit, instances: ['mtg-bots-learner.service'] },
	infer: { file: HOST_FILES.inferUnit, instances: ['mtg-bots-infer.service'] },
	actor: {
		file: HOST_FILES.actorUnit,
		instances: Array.from(
			{ length: ACTOR_PROCESSES_PER_HOST },
			(_, index) => `mtg-bots-actor@${index + 1}.service`,
		),
	},
} as const satisfies Record<Workload, { file: HostFile; instances: readonly string[] }>;

/** Values the host files read as `@@NAME@@`. */
export interface HostValues {
	readonly region: string;
	readonly bucket: string;
	readonly registry: string;
	readonly runParameter: string;
	readonly inferParameter: string;
	readonly logGroupPrefix: string;
	readonly inferPort: number;
	readonly repoCpu: string;
	readonly repoGpu: string;
	readonly repoLearner: string;
}

/**
 * Boot script for one fleet. It installs Docker and jq, writes the mtg-bots scripts and systemd
 * units, and enables the units this fleet runs. Each workload unit reads the run from SSM when
 * it starts and exits at once while no run is set.
 */
export function hostUserData(fleet: FleetSpec, values: HostValues): ec2.UserData {
	const templateValues = {
		REGION: values.region,
		BUCKET: values.bucket,
		REGISTRY: values.registry,
		RUN_PARAMETER: values.runParameter,
		INFER_PARAMETER: values.inferParameter,
		LOG_GROUP_PREFIX: values.logGroupPrefix,
		INFER_PORT: values.inferPort,
		REPO_CPU: values.repoCpu,
		REPO_GPU: values.repoGpu,
		REPO_LEARNER: values.repoLearner,
		DATA_DIR,
		SPOT_POLL_SECONDS: HOST_TIMINGS.spotPollSeconds,
		STOP_SECONDS: HOST_TIMINGS.stopSeconds,
		STOP_TIMEOUT_SECONDS: HOST_TIMINGS.stopTimeoutSeconds,
		RESTART_SECONDS: HOST_TIMINGS.restartSeconds,
		CHECKPOINT_SYNC_SECONDS: HOST_TIMINGS.checkpointSyncSeconds,
	} as const satisfies Record<string, string | number>;

	const files: HostFile[] = [HOST_FILES.container, HOST_FILES.spotWatch, HOST_FILES.spotWatchUnit];
	const enabled: string[] = ['mtg-bots-spot-watch.service'];
	if (fleet.syncsCheckpoints) {
		files.push(
			HOST_FILES.checkpointSync,
			HOST_FILES.checkpointSyncUnit,
			HOST_FILES.checkpointSyncTimer,
		);
		enabled.push('mtg-bots-checkpoint-sync.timer');
	}
	if (fleet.publishesInferEndpoint) {
		files.push(HOST_FILES.publishEndpoint, HOST_FILES.publishEndpointUnit);
		enabled.push('mtg-bots-publish-endpoint.service');
	}
	for (const workload of fleet.workloads) {
		const workloadUnit = WORKLOAD_UNITS[workload];
		files.push(workloadUnit.file);
		enabled.push(...workloadUnit.instances);
	}

	const userData = ec2.UserData.forLinux();
	userData.addCommands(
		'set -euo pipefail',
		'dnf install -y docker jq',
		'systemctl enable --now docker',
		`mkdir -p ${DATA_DIR}`,
		...files.flatMap((file) => writeFileCommands(file, templateValues)),
		'systemctl daemon-reload',
		`systemctl enable --now ${enabled.join(' ')}`,
	);
	return userData;
}

function writeFileCommands(
	file: HostFile,
	values: Readonly<Record<string, string | number>>,
): string[] {
	const template = readFileSync(join(HOST_FILES_DIR, file.source), 'utf8');
	const body = renderTemplate(template, values, file.source).trimEnd();
	return [
		`cat > ${file.target} <<'${HEREDOC_END}'`,
		body,
		HEREDOC_END,
		`chmod ${file.mode} ${file.target}`,
	];
}
