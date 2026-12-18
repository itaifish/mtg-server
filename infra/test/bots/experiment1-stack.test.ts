import * as cdk from 'aws-cdk-lib';
import { Template } from 'aws-cdk-lib/assertions';
import { EXPERIMENT1_ENV, EXPERIMENT1_STACK_NAME } from '../../lib/bots/experiment1-config';
import { Experiment1Context } from '../../lib/bots/experiment1-context';
import { Experiment1Stack } from '../../lib/bots/experiment1-stack';
import { maskAssetHashes } from '../mask-asset-hashes';

const CASES = {
	spot: { availabilityZone: 'us-east-2a', onDemandGpu: false, costTagActive: false },
	'on-demand GPU with the cost tag': {
		availabilityZone: 'us-east-2b',
		onDemandGpu: true,
		costTagActive: true,
	},
} as const satisfies Record<string, Experiment1Context>;

describe.each(Object.entries(CASES))('Experiment1Stack (%s)', (_name, context) => {
	it('matches snapshot', () => {
		const stack = new Experiment1Stack(new cdk.App(), EXPERIMENT1_STACK_NAME, {
			...context,
			env: EXPERIMENT1_ENV,
		});

		expect(maskAssetHashes(Template.fromStack(stack).toJSON())).toMatchSnapshot();
	});
});
