import { FLEETS } from '../../lib/bots/experiment1-config';
import { onDemandPrice } from '../../lib/bots/lambda/spend-accumulator';

describe('fleet instance types', () => {
	const types = Object.values(FLEETS).flatMap((spec) => spec.instanceTypes);

	it.each(types)('the spend meter has an on-demand price for %s', (instanceType) => {
		expect(onDemandPrice(instanceType)).toBeGreaterThan(0);
	});

	it('lists each type once per group', () => {
		for (const spec of Object.values(FLEETS)) {
			expect(new Set(spec.instanceTypes).size).toBe(spec.instanceTypes.length);
		}
	});

	it('orders each group cheapest on-demand price first', () => {
		for (const spec of Object.values(FLEETS)) {
			const prices = spec.instanceTypes.map(onDemandPrice);
			expect(prices).toEqual([...prices].sort((a, b) => a - b));
		}
	});
});
