import * as fs from 'fs';
import * as path from 'path';

const DOCKER_DIR = path.join(__dirname, '..', '..', '..', 'bots', 'docker');
const STAGE = /^FROM\s/m;
const CREATES_HOME = /useradd[^\n]*--create-home --home-dir "\$APP_HOME"/;
const NO_HOME = /--no-create-home/;
const SETS_HOME = /^ENV HOME=\$APP_HOME\b/m;
const CACHES_UNDER_HOME = {
	TRITON_CACHE_DIR: /\bTRITON_CACHE_DIR=\$APP_HOME\//,
	TORCHINDUCTOR_CACHE_DIR: /\bTORCHINDUCTOR_CACHE_DIR=\$APP_HOME\//,
} as const satisfies Record<string, RegExp>;
const IMAGES_WITH_A_USER = ['gpu', 'learner'] as const;

function finalStage(image: string): string {
	const stages = fs.readFileSync(path.join(DOCKER_DIR, `${image}.Dockerfile`), 'utf8').split(STAGE);
	return stages[stages.length - 1];
}

describe.each(IMAGES_WITH_A_USER)('%s.Dockerfile', (image) => {
	it('gives the runtime user a home directory and points HOME at it', () => {
		const stage = finalStage(image);

		expect(stage).toMatch(CREATES_HOME);
		expect(stage).not.toMatch(NO_HOME);
		expect(stage).toMatch(SETS_HOME);
	});
});

describe('learner.Dockerfile', () => {
	it.each(Object.entries(CACHES_UNDER_HOME))('puts %s under the home directory', (_, pattern) => {
		expect(finalStage('learner')).toMatch(pattern);
	});
});
