import type { LoadSummary } from './stats';
import { loadRunFailures } from './verdict';

function summary(overrides: Partial<LoadSummary> = {}): LoadSummary {
	return {
		elapsedSeconds: 60,
		requests: 500,
		requestsPerSecond: 8,
		gamesStarted: 4,
		gamesFinished: 4,
		gamesAborted: 0,
		serverErrors: 0,
		operations: [],
		errors: {},
		...overrides,
	};
}

describe('loadRunFailures', () => {
	it('passes a run where games started and none aborted or hit a 5xx', () => {
		expect(loadRunFailures(summary())).toEqual([]);
	});

	it('fails a run with a 5xx answer', () => {
		expect(loadRunFailures(summary({ serverErrors: 2 }))).toEqual(['5xx answers: 2']);
	});

	it('fails a run where a game aborted on a 4xx', () => {
		expect(loadRunFailures(summary({ gamesAborted: 1 }))).toEqual(['games aborted on an error: 1']);
	});

	it('fails a run where no game started', () => {
		expect(
			loadRunFailures(summary({ gamesStarted: 0, gamesFinished: 0, gamesAborted: 3 })),
		).toEqual(['games aborted on an error: 3', 'no game started']);
	});
});
