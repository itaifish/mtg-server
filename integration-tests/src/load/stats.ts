const MS_PER_SECOND = 1000;
const SERVER_ERROR_MIN_STATUS = 500;
const NO_STATUS = 'no status';
/** Figures are reported to a tenth. */
const TENTHS = 10;
export const PERCENTILES = [0.5, 0.95, 0.99] as const;

export interface OperationSummary {
	operation: string;
	count: number;
	perSecond: number;
	p50Ms: number;
	p95Ms: number;
	p99Ms: number;
	maxMs: number;
	meanResponseBytes: number;
}

export interface LoadSummary {
	elapsedSeconds: number;
	requests: number;
	requestsPerSecond: number;
	gamesStarted: number;
	gamesFinished: number;
	gamesAborted: number;
	serverErrors: number;
	operations: OperationSummary[];
	errors: Record<string, number>;
}

/** The nearest-rank percentile of values sorted in ascending order. */
export function percentile(sorted: readonly number[], fraction: number): number {
	if (sorted.length === 0) return 0;
	const rank = Math.ceil(fraction * sorted.length);
	return sorted[Math.min(Math.max(rank, 1), sorted.length) - 1];
}

function errorKey(operation: string, status: number | undefined, name: string): string {
	return `${operation} ${status ?? NO_STATUS} ${name}`;
}

function round(value: number): number {
	return Math.round(value * TENTHS) / TENTHS;
}

export class LoadStats {
	private readonly latencies = new Map<string, number[]>();
	private readonly responseBytes = new Map<string, number[]>();
	private readonly errors = new Map<string, number>();
	private serverErrors = 0;
	gamesStarted = 0;
	gamesFinished = 0;
	gamesAborted = 0;

	recordLatency(operation: string, ms: number): void {
		const values = this.latencies.get(operation) ?? [];
		values.push(ms);
		this.latencies.set(operation, values);
	}

	recordResponseBytes(operation: string, bytes: number): void {
		const values = this.responseBytes.get(operation) ?? [];
		values.push(bytes);
		this.responseBytes.set(operation, values);
	}

	recordError(operation: string, status: number | undefined, name: string): void {
		const key = errorKey(operation, status, name);
		this.errors.set(key, (this.errors.get(key) ?? 0) + 1);
		if (status !== undefined && status >= SERVER_ERROR_MIN_STATUS) this.serverErrors++;
	}

	summary(elapsedMs: number): LoadSummary {
		const elapsedSeconds = elapsedMs / MS_PER_SECOND;
		const operations = [...this.latencies.entries()]
			.sort(([a], [b]) => a.localeCompare(b))
			.map(([operation, values]) => {
				const sorted = [...values].sort((a, b) => a - b);
				const [p50, p95, p99] = PERCENTILES.map((fraction) => percentile(sorted, fraction));
				const bytes = this.responseBytes.get(operation) ?? [];
				const totalBytes = bytes.reduce((sum, value) => sum + value, 0);
				return {
					operation,
					count: values.length,
					perSecond: round(values.length / elapsedSeconds),
					p50Ms: round(p50),
					p95Ms: round(p95),
					p99Ms: round(p99),
					maxMs: round(sorted[sorted.length - 1]),
					meanResponseBytes: bytes.length > 0 ? Math.round(totalBytes / bytes.length) : 0,
				};
			});
		const requests = operations.reduce((sum, operation) => sum + operation.count, 0);
		return {
			elapsedSeconds: round(elapsedSeconds),
			requests,
			requestsPerSecond: round(requests / elapsedSeconds),
			gamesStarted: this.gamesStarted,
			gamesFinished: this.gamesFinished,
			gamesAborted: this.gamesAborted,
			serverErrors: this.serverErrors,
			operations,
			errors: Object.fromEntries([...this.errors.entries()].sort(([a], [b]) => a.localeCompare(b))),
		};
	}
}

/** The summary as an aligned table, one operation per row. */
export function formatSummary(summary: LoadSummary): string {
	const header = ['operation', 'count', 'per s', 'p50 ms', 'p95 ms', 'p99 ms', 'max ms', 'bytes'];
	const rows = summary.operations.map((op) =>
		[
			op.operation,
			op.count,
			op.perSecond,
			op.p50Ms,
			op.p95Ms,
			op.p99Ms,
			op.maxMs,
			op.meanResponseBytes,
		].map(String),
	);
	const widths = header.map((title, column) =>
		Math.max(title.length, ...rows.map((row) => row[column].length)),
	);
	const line = (cells: string[]) =>
		cells.map((cell, column) => cell.padEnd(widths[column])).join('  ');
	const errors = Object.entries(summary.errors).map(([key, count]) => `  ${key}: ${count}`);
	return [
		`${summary.requests} requests in ${summary.elapsedSeconds} s (${summary.requestsPerSecond}/s)`,
		`games: ${summary.gamesStarted} started, ${summary.gamesFinished} played out, ${summary.gamesAborted} aborted`,
		`5xx responses: ${summary.serverErrors}`,
		line(header),
		...rows.map(line),
		errors.length > 0 ? `errors:\n${errors.join('\n')}` : 'errors: none',
	].join('\n');
}
