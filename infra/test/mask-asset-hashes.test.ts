import {
	ASSET_HASH_PLACEHOLDER,
	DESTINATION_HASH_PLACEHOLDER,
	maskAssetHashes,
} from './mask-asset-hashes';

const ASSET_HASH = 'c7f823d90a57cbc520cd3d81f709f5e814b5eb54b012212a0cfacfa3fbef313f';
const REPOSITORY = 'cdk-hnb659fds-container-assets-123456789012-us-east-1';

describe('maskAssetHashes', () => {
	it('replaces an image tag and an S3 key nested in a template', () => {
		const template = {
			Resources: {
				TaskDef: { Image: { 'Fn::Sub': `${REPOSITORY}:${ASSET_HASH}` } },
				Handler: { Code: { S3Key: `${ASSET_HASH}.zip` } },
			},
		};

		expect(maskAssetHashes(template)).toEqual({
			Resources: {
				TaskDef: { Image: { 'Fn::Sub': `${REPOSITORY}:${ASSET_HASH_PLACEHOLDER}` } },
				Handler: { Code: { S3Key: `${ASSET_HASH_PLACEHOLDER}.zip` } },
			},
		});
	});

	it('replaces the destination hash in a publish command', () => {
		const template = {
			BuildSpec: `cdk-assets publish \\"${ASSET_HASH}:123456789012-us-east-1-9e5b1352\\"`,
		};

		expect(maskAssetHashes(template)).toEqual({
			BuildSpec: `cdk-assets publish \\"${ASSET_HASH_PLACEHOLDER}:123456789012-us-east-1-${DESTINATION_HASH_PLACEHOLDER}\\"`,
		});
	});

	it('leaves shorter hex strings and account ids alone', () => {
		const template = { LogicalId: 'MtgServiceLB0A1B2C3D', Account: '123456789012' };

		expect(maskAssetHashes(template)).toEqual(template);
	});
});
