/** Environment variable names the stack sets and the Lambda handlers read. */
export const LAMBDA_ENV = {
	projectTagKey: 'PROJECT_TAG_KEY',
	projectTagValue: 'PROJECT_TAG_VALUE',
	stateParameter: 'STATE_PARAMETER',
	metricNamespace: 'METRIC_NAMESPACE',
	metricName: 'METRIC_NAME',
} as const satisfies Record<string, string>;

export function requiredEnv(name: string): string {
	const value = process.env[name];
	if (value === undefined || value === '') {
		throw new Error(`Environment variable ${name} is not set.`);
	}
	return value;
}
