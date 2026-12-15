import * as fs from 'fs';
import * as path from 'path';
import * as cdk from 'aws-cdk-lib';
import { MtgServerStack } from '../lib/infra-stack';
import { maskAssetHashes } from './mask-asset-hashes';

interface AssetManifest {
	readonly dockerImages?: Record<string, { readonly source: unknown }>;
}

describe('container image asset', () => {
	it('matches the snapshot of its docker build inputs', () => {
		const app = new cdk.App();
		const stack = new MtgServerStack(app, 'MtgServer-beta', {
			stage: 'beta',
			osPatchEpoch: '2026-11-30',
			env: { account: '123456789012', region: 'us-east-1' },
		});

		const manifestFile = path.join(app.synth().directory, `${stack.artifactId}.assets.json`);
		const manifest: AssetManifest = JSON.parse(fs.readFileSync(manifestFile, 'utf8'));
		const buildInputs = Object.values(manifest.dockerImages ?? {}).map((image) => image.source);

		expect(maskAssetHashes(buildInputs)).toMatchSnapshot();
	});
});
