import * as fs from 'fs';
import * as path from 'path';

const LEARNER_DOCKERFILE = path.join(
	__dirname,
	'..',
	'..',
	'..',
	'bots',
	'docker',
	'learner.Dockerfile',
);
const STAGE = /^FROM\s/m;
const APT_INSTALL = /apt-get install[^\n]*\bgcc\b/;

describe('learner.Dockerfile', () => {
	it('installs a C compiler in the final stage, which Triton needs for torch.compile on CUDA', () => {
		const stages = fs.readFileSync(LEARNER_DOCKERFILE, 'utf8').split(STAGE);

		expect(stages[stages.length - 1]).toMatch(APT_INSTALL);
	});
});
