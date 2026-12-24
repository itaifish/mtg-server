import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import * as cdk from 'aws-cdk-lib';
import { DockerImageAsset } from 'aws-cdk-lib/aws-ecr-assets';

const REPO_ROOT = path.join(__dirname, '..', '..');
const BUILD_CONFIG_FILES = ['.dockerignore', 'Dockerfile'];
const FIXTURE_PREFIX = 'mtg-docker-context-';
const FILE_CONTENT = 'original';
const CHANGED_CONTENT = 'changed';

/** Every path the Dockerfile copies into the builder stage. */
const IMAGE_INPUTS = [
	'Cargo.toml',
	'Cargo.lock',
	'server/src/main.rs',
	'engine/src/lib.rs',
	'mtg-server-sdk/src/lib.rs',
	'bots/contract/rust/Cargo.toml',
	'bots/contract/schema.json',
	'bots/contract/card_ids.csv',
	'bots/contract/policy.proto',
	'bots/env/Cargo.toml',
	'bots/env/src/lib.rs',
	'bots/encode/Cargo.toml',
	'bots/encode/src/lib.rs',
	'bots/bot/Cargo.toml',
	'bots/bot/build.rs',
	'bots/bot/src/lib.rs',
	'frontend/src/utils/presetDecks.json',
];

const FILES_OUTSIDE_THE_IMAGE = [
	'PROGRESS.md',
	'README.md',
	'MagicComprehensiveRules.txt',
	'target/release/mtg-server',
	'frontend/src/App.tsx',
	'integration-tests/game.test.ts',
	'infra/lib/infra-stack.ts',
	'model/build/model.json',
	'smithy-rs/README.md',
	'.git/HEAD',
	'frontend/src/utils/decklist.ts',
	'bots/bot/tests/parity.rs',
	'bots/bot/fixtures/fake_policy.onnx',
	'bots/contract/python/pyproject.toml',
	'bots/contract/fixtures/encode_vectors.json',
	'bots/contract/scripts/build_ids.py',
	'bots/learner/pyproject.toml',
];

function writeFile(root: string, relativePath: string, content: string): void {
	const file = path.join(root, relativePath);
	fs.mkdirSync(path.dirname(file), { recursive: true });
	fs.writeFileSync(file, content);
}

function imageAssetHash(directory: string): string {
	// CDK caches the hash per directory, and these tests change the directory between calls.
	cdk.AssetStaging.clearAssetHashCache();
	const stack = new cdk.Stack(new cdk.App());
	return new DockerImageAsset(stack, 'Image', { directory }).assetHash;
}

describe('Docker build context', () => {
	let context: string;
	let originalHash: string;

	beforeEach(() => {
		context = fs.mkdtempSync(path.join(os.tmpdir(), FIXTURE_PREFIX));
		for (const file of BUILD_CONFIG_FILES) {
			fs.copyFileSync(path.join(REPO_ROOT, file), path.join(context, file));
		}
		for (const file of IMAGE_INPUTS) {
			writeFile(context, file, FILE_CONTENT);
		}
		originalHash = imageAssetHash(context);
	});

	afterEach(() => {
		fs.rmSync(context, { recursive: true, force: true });
	});

	it.each(FILES_OUTSIDE_THE_IMAGE)('keeps the image asset hash when %s appears', (file) => {
		writeFile(context, file, FILE_CONTENT);

		expect(imageAssetHash(context)).toBe(originalHash);
	});

	it.each(IMAGE_INPUTS)('moves the image asset hash when %s changes', (file) => {
		writeFile(context, file, CHANGED_CONTENT);

		expect(imageAssetHash(context)).not.toBe(originalHash);
	});
});
