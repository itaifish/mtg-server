const DEFAULT_GAMES = 50;
const DEFAULT_MINUTES = 5;
/**
 * Far enough for most greedy games to end, short enough that a slot plays
 * several games in a run.
 */
const DEFAULT_TURN_CAP = 20;

export interface LoadConfig {
	/** Games played at the same time. Each slot starts a new game when one ends. */
	games: number;
	minutes: number;
	turnCap: number;
	/** Where to write the summary as JSON, if anywhere. */
	reportPath?: string;
}

function positiveNumber(env: NodeJS.ProcessEnv, name: string, fallback: number): number {
	const text = env[name];
	if (text === undefined || text === '') return fallback;
	const value = Number(text);
	if (!Number.isFinite(value) || value <= 0) {
		throw new Error(`${name} must be a positive number, not ${JSON.stringify(text)}`);
	}
	return value;
}

export function readLoadConfig(env: NodeJS.ProcessEnv): LoadConfig {
	return {
		games: Math.floor(positiveNumber(env, 'LOAD_GAMES', DEFAULT_GAMES)),
		minutes: positiveNumber(env, 'LOAD_MINUTES', DEFAULT_MINUTES),
		turnCap: Math.floor(positiveNumber(env, 'LOAD_TURN_CAP', DEFAULT_TURN_CAP)),
		reportPath: env.LOAD_REPORT || undefined,
	};
}
