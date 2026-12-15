import * as cdk from 'aws-cdk-lib';
import { Template } from 'aws-cdk-lib/assertions';
import { MtgPipelineStack } from '../lib/pipeline-stack';
import { maskAssetHashes } from './mask-asset-hashes';

describe('MtgPipelineStack', () => {
	it('matches snapshot', () => {
		const stack = new MtgPipelineStack(new cdk.App(), 'MtgServerPipeline', {
			githubOwner: 'itaifish',
			githubRepo: 'mtg-server',
			githubBranch: 'main',
			githubTokenSecretName: 'mtg-server/github-token',
			osPatchEpoch: '2026-11-30',
			env: { account: '123456789012', region: 'us-east-1' },
		});

		expect(maskAssetHashes(Template.fromStack(stack).toJSON())).toMatchSnapshot();
	});
});
