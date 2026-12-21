import * as fs from 'fs';
import * as path from 'path';
import { IgnoreStrategy } from 'aws-cdk-lib';

const REPO_ROOT = path.join(__dirname, '..', '..', '..');
const DOCKER_DIR = path.join(REPO_ROOT, 'bots', 'docker');
const IMAGES = ['cpu', 'gpu', 'learner'] as const;

/** The crates `cargo build -p mtg-bot` compiles from this repository. */
const MTG_BOT_CRATES = ['engine', 'bots/contract/rust', 'bots/env', 'bots/encode', 'bots/bot'];
const INCLUDE_MACRO = /include_(?:str|bytes)!\(\s*"([^"]+)"\s*\)/g;
const COPY_FROM_CONTEXT = /^COPY\s+(?!--from)(.+)$/gm;
const WHOLE_CONTEXT = '.';
const PRESET_DECKS = 'frontend/src/utils/presetDecks.json';

function rustFiles(directory: string): string[] {
	return fs.readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
		const full = path.join(directory, entry.name);
		if (entry.isDirectory()) {
			return rustFiles(full);
		}
		return entry.name.endsWith('.rs') ? [full] : [];
	});
}

/** Every file the mtg-bot crates read at compile time with `include_str!` or `include_bytes!`. */
function compiledInFiles(): string[] {
	const files = new Set<string>();
	for (const crate of MTG_BOT_CRATES) {
		const crateDir = path.join(REPO_ROOT, crate);
		const sources = rustFiles(path.join(crateDir, 'src'));
		const buildScript = path.join(crateDir, 'build.rs');
		if (fs.existsSync(buildScript)) {
			sources.push(buildScript);
		}
		for (const source of sources) {
			for (const match of fs.readFileSync(source, 'utf8').matchAll(INCLUDE_MACRO)) {
				const included = path.resolve(path.dirname(source), match[1]);
				files.add(path.relative(REPO_ROOT, included).split(path.sep).join('/'));
			}
		}
	}
	return [...files].sort();
}

function dockerignorePatterns(image: string): string[] {
	return fs
		.readFileSync(path.join(DOCKER_DIR, `${image}.Dockerfile.dockerignore`), 'utf8')
		.split('\n')
		.map((line) => line.trim())
		.filter((line) => line !== '' && !line.startsWith('#'));
}

/** The source paths of every `COPY` that reads the build context, not another stage. */
function contextCopySources(image: string): string[] {
	const dockerfile = fs.readFileSync(path.join(DOCKER_DIR, `${image}.Dockerfile`), 'utf8');
	return [...dockerfile.matchAll(COPY_FROM_CONTEXT)].flatMap((match) => {
		const parts = match[1].trim().split(/\s+/);
		return parts.slice(0, -1);
	});
}

function copied(file: string, sources: string[]): boolean {
	return sources.some(
		(source) =>
			source === WHOLE_CONTEXT ||
			source === file ||
			(source.endsWith('/') && file.startsWith(source)),
	);
}

describe('Experiment 1 image build contexts', () => {
	const files = compiledInFiles();

	it('finds the preset decklists that mtg-engine compiles in', () => {
		expect(files).toContain(PRESET_DECKS);
	});

	describe.each(IMAGES)('%s image', (image) => {
		const ignore = IgnoreStrategy.docker(REPO_ROOT, dockerignorePatterns(image));
		const sources = contextCopySources(image);

		it.each(files)('admits %s through the dockerignore', (file) => {
			expect(ignore.ignores(path.join(REPO_ROOT, file))).toBe(false);
		});

		it.each(files)('copies %s into the builder', (file) => {
			expect(copied(file, sources)).toBe(true);
		});
	});
});
