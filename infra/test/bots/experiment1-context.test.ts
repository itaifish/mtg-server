import * as cdk from 'aws-cdk-lib';
import { experiment1ContextFrom } from '../../lib/bots/experiment1-context';

function contextOf(context: Record<string, unknown>) {
	return experiment1ContextFrom(new cdk.App({ context }).node);
}

describe('experiment1ContextFrom', () => {
	it('requires a zone', () => {
		expect(() => contextOf({})).toThrow('Context value az is required');
	});

	it.each(['us-east-1a', 'us-east-2', 'us-east-2ab'])('rejects the zone %s', (az) => {
		expect(() => contextOf({ az })).toThrow('must be a zone in us-east-2');
	});

	it('reads string and boolean flags', () => {
		expect(contextOf({ az: 'us-east-2c', onDemandGpu: 'true', costTagActive: true })).toEqual({
			availabilityZone: 'us-east-2c',
			onDemandGpu: true,
			costTagActive: true,
		});
	});

	it('defaults the flags to false', () => {
		expect(contextOf({ az: 'us-east-2a' })).toMatchObject({
			onDemandGpu: false,
			costTagActive: false,
		});
	});

	it.each(['yes', 'toString', 1])('rejects the flag value %p', (onDemandGpu) => {
		expect(() => contextOf({ az: 'us-east-2a', onDemandGpu })).toThrow(
			'Context value onDemandGpu must be true or false',
		);
	});
});
