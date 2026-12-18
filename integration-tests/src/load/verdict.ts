import type { LoadSummary } from './stats';

/**
 * Why the load run failed, or an empty list when it passed. A run where no
 * game started, or where a game aborted on an error, measured nothing useful
 * even with no 5xx answer.
 */
export function loadRunFailures(summary: LoadSummary): string[] {
	const failures: string[] = [];
	if (summary.serverErrors > 0) failures.push(`5xx answers: ${summary.serverErrors}`);
	if (summary.gamesAborted > 0) failures.push(`games aborted on an error: ${summary.gamesAborted}`);
	if (summary.gamesStarted === 0) failures.push('no game started');
	return failures;
}
