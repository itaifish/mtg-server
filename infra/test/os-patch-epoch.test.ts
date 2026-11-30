import { OS_PATCH_EPOCH_BUILD_ARG, currentOsPatchEpoch } from '../lib/os-patch-epoch';

const MS_PER_WEEK = 7 * 24 * 60 * 60 * 1000;

describe('currentOsPatchEpoch', () => {
	it("formats the epoch as the week's Monday", () => {
		expect(currentOsPatchEpoch(new Date('2026-12-03T14:03:00Z'))).toBe('2026-11-30');
	});

	it('returns the same day on a Monday', () => {
		expect(currentOsPatchEpoch(new Date('2026-11-30T00:00:00Z'))).toBe('2026-11-30');
	});

	it('is stable across a week', () => {
		expect(currentOsPatchEpoch(new Date('2026-11-30T00:00:00Z'))).toBe(
			currentOsPatchEpoch(new Date('2026-12-06T23:59:59Z')),
		);
	});

	it('changes across a week boundary', () => {
		expect(currentOsPatchEpoch(new Date('2026-12-06T23:59:59Z'))).not.toBe(
			currentOsPatchEpoch(new Date('2026-12-07T00:00:00Z')),
		);
	});

	it('reaches back across a month boundary', () => {
		expect(currentOsPatchEpoch(new Date('2026-10-01T12:00:00Z'))).toBe('2026-09-28');
	});

	it('defaults to the Monday of the current week', () => {
		const epoch = new Date(`${currentOsPatchEpoch()}T00:00:00Z`);
		expect(epoch.getUTCDay()).toBe(1);
		const elapsed = Date.now() - epoch.getTime();
		expect(elapsed).toBeGreaterThanOrEqual(0);
		expect(elapsed).toBeLessThan(MS_PER_WEEK);
	});
});

describe('OS_PATCH_EPOCH_BUILD_ARG', () => {
	it('matches the ARG name in the Dockerfile', () => {
		expect(OS_PATCH_EPOCH_BUILD_ARG).toBe('PATCH_EPOCH');
	});
});
