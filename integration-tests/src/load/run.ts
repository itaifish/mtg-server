import { writeFileSync } from 'node:fs';
import { setTimeout as sleep } from 'node:timers/promises';
import { performance } from 'node:perf_hooks';

import type { Deck } from '../decks';
import { BOROS_ENERGY, ELDRAZI_TRON, PINNACLE_AFFINITY } from '../decks';
import { cleanupGame, setupMatch, type GameSetup } from '../game-helpers';
import { playGreedyGame } from '../greedy-player';
import { API_URL } from '../test-helpers';
import { DeadlineReached, instrumentClients, withDeadline, withoutDeadline } from './instrument';
import { readLoadConfig, type LoadConfig } from './config';
import { formatSummary, LoadStats } from './stats';
import { loadRunFailures } from './verdict';

const MS_PER_SECOND = 1000;
const SECONDS_PER_MINUTE = 60;
const GAME_OPERATION = 'Game';
const ABORT_REASON_LENGTH = 100;
const FAILURE_EXIT_CODE = 1;
const PROGRESS_INTERVAL_MS = 30_000;
/**
 * A slot whose game failed waits this long, so a server that refuses every
 * game is not asked again in a tight loop.
 */
const ABORT_BACKOFF_MS = 1000;

const DECKS: readonly Deck[] = [BOROS_ENERGY, ELDRAZI_TRON, PINNACLE_AFFINITY];
/** Every ordered pair of decks, so each deck plays from both seats. */
const MATCHUPS: readonly [Deck, Deck][] = DECKS.flatMap((first) =>
	DECKS.map((second): [Deck, Deck] => [first, second]),
);

function abortReason(error: unknown): string {
	const { name, message } = error instanceof Error ? error : new Error(String(error));
	return `${name}: ${message.split('\n')[0].slice(0, ABORT_REASON_LENGTH)}`;
}

/**
 * Plays games one after another in one slot until the deadline. A game the
 * deadline interrupts is conceded and does not count as aborted.
 */
async function playSlot(slot: number, config: LoadConfig, deadline: number, stats: LoadStats) {
	for (let game = slot; performance.now() < deadline; game += config.games) {
		const [aliceDeck, bobDeck] = MATCHUPS[game % MATCHUPS.length];
		let setup: GameSetup | undefined;
		try {
			await withDeadline(deadline, async () => {
				setup = await setupMatch(aliceDeck, bobDeck);
				stats.gamesStarted++;
				await playGreedyGame(setup.gameId, [setup.aliceId, setup.bobId], config.turnCap);
				stats.gamesFinished++;
			});
		} catch (error) {
			if (!(error instanceof DeadlineReached)) {
				stats.gamesAborted++;
				stats.recordError(GAME_OPERATION, undefined, abortReason(error));
				await sleep(ABORT_BACKOFF_MS);
			}
		} finally {
			const played = setup;
			if (played)
				await withoutDeadline(() => cleanupGame(played.gameId, [played.aliceId, played.bobId]));
		}
	}
}

async function main(): Promise<number> {
	const config = readLoadConfig(process.env);
	const stats = new LoadStats();
	instrumentClients(stats);
	console.log(
		`Load test against ${API_URL}: ${config.games} concurrent games for ` +
			`${config.minutes} min, turn cap ${config.turnCap}`,
	);
	const start = performance.now();
	const deadline = start + config.minutes * SECONDS_PER_MINUTE * MS_PER_SECOND;
	const progress = setInterval(() => {
		const { requests, gamesFinished, serverErrors } = stats.summary(performance.now() - start);
		console.log(`${requests} requests, ${gamesFinished} games played out, ${serverErrors} 5xx`);
	}, PROGRESS_INTERVAL_MS);
	const slots = Array.from({ length: config.games }, (_, slot) =>
		playSlot(slot, config, deadline, stats),
	);
	await Promise.all(slots);
	clearInterval(progress);
	const summary = stats.summary(performance.now() - start);
	console.log(formatSummary(summary));
	if (config.reportPath)
		writeFileSync(config.reportPath, JSON.stringify({ config, summary }, null, '\t'));
	const failures = loadRunFailures(summary);
	for (const failure of failures) console.error(`Load run failed: ${failure}`);
	return failures.length > 0 ? FAILURE_EXIT_CODE : 0;
}

main().then(
	(code) => process.exit(code),
	(error) => {
		console.error(error);
		process.exit(FAILURE_EXIT_CODE);
	},
);
