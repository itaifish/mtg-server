import * as fs from 'fs';
import * as path from 'path';
import { EMF_METRICS, EMF_NAMESPACE, EMF_STAGE_DIMENSION } from '../lib/infra-stack';

/** The server file that names every metric it emits. */
const SERVER_METRICS_SOURCE = path.join(
	__dirname,
	'..',
	'..',
	'server',
	'src',
	'telemetry',
	'metrics.rs',
);

/** Every string literal in the Rust source. */
function rustStringLiterals(source: string): Set<string> {
	return new Set([...source.matchAll(/"([^"\\]*)"/g)].map((match) => match[1]));
}

describe('EMF names', () => {
	const literals = rustStringLiterals(fs.readFileSync(SERVER_METRICS_SOURCE, 'utf8'));

	it.each(Object.values(EMF_METRICS))('the server emits %s', (name) => {
		expect(literals).toContain(name);
	});

	it('the server uses the same namespace and stage dimension', () => {
		expect(literals).toContain(EMF_NAMESPACE);
		expect(literals).toContain(EMF_STAGE_DIMENSION);
	});
});
