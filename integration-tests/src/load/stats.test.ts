import { formatSummary, LoadStats, percentile } from './stats';

const OPERATION = 'GetGameState';
const ELAPSED_MS = 2000;

describe('percentile', () => {
	const sorted = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];

	it('takes the nearest rank', () => {
		expect(percentile(sorted, 0.5)).toBe(5);
		expect(percentile(sorted, 0.95)).toBe(10);
		expect(percentile(sorted, 0.1)).toBe(1);
	});

	it('is zero with no values', () => {
		expect(percentile([], 0.5)).toBe(0);
	});
});

describe('LoadStats', () => {
	it('summarizes latency, throughput, and response size per operation', () => {
		const stats = new LoadStats();
		[30, 10, 20, 40].forEach((ms) => stats.recordLatency(OPERATION, ms));
		[100, 300].forEach((bytes) => stats.recordResponseBytes(OPERATION, bytes));

		const [summary] = stats.summary(ELAPSED_MS).operations;

		expect(summary).toEqual({
			operation: OPERATION,
			count: 4,
			perSecond: 2,
			p50Ms: 20,
			p95Ms: 40,
			p99Ms: 40,
			maxMs: 40,
			meanResponseBytes: 200,
		});
	});

	it('counts 5xx responses apart from other errors', () => {
		const stats = new LoadStats();
		stats.recordError(OPERATION, 500, 'InternalServerError');
		stats.recordError(OPERATION, 500, 'InternalServerError');
		stats.recordError(OPERATION, 409, 'ConflictError');
		stats.recordError(OPERATION, undefined, 'ECONNRESET');

		const summary = stats.summary(ELAPSED_MS);

		expect(summary.serverErrors).toBe(2);
		expect(summary.errors).toEqual({
			[`${OPERATION} 409 ConflictError`]: 1,
			[`${OPERATION} 500 InternalServerError`]: 2,
			[`${OPERATION} no status ECONNRESET`]: 1,
		});
	});

	it('formats one row per operation and lists the errors', () => {
		const stats = new LoadStats();
		stats.recordLatency(OPERATION, 12);
		stats.recordError(OPERATION, 503, 'ServiceUnavailable');

		const text = formatSummary(stats.summary(ELAPSED_MS));

		expect(text).toContain('5xx responses: 1');
		expect(text).toMatch(new RegExp(`^${OPERATION}\\s+1\\s`, 'm'));
		expect(text).toContain(`${OPERATION} 503 ServiceUnavailable: 1`);
	});
});
