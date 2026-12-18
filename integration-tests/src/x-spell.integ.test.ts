import type { GetGameStateCommandOutput, SymbolPaymentEntry } from '@mtg-server/client';

import {
	cleanupGame,
	findAction,
	findAllActions,
	getPlayerOptions,
	getState,
	passPriority,
	setupGame,
	submitAction,
} from './game-helpers';
import { timeoutForRoundTrips } from './test-helpers';

const CHALICE = 'Chalice of the Void';

/**
 * Every card is a Wastes or a Chalice of the Void ({X}{X}), so every draw is
 * a land or the spell, and Alice has six lands for X=3 by her sixth turn.
 */
const DECK = [
	{ cardName: 'Wastes', count: 40 },
	{ cardName: CHALICE, count: 20 },
];

const MAX_PRIORITY_STOPS = 5000;
/**
 * Alice's sixth land comes on turn 11 at the earliest. About twice the most
 * a run has taken.
 */
const TEST_TIMEOUT_MS = timeoutForRoundTrips(1200);
const X = 3;
const X_SYMBOLS = 2;
const MANA_NEEDED = X * X_SYMBOLS;
const COLORLESS = 'COLORLESS' as const;
const CHARGE_COUNTER = /charge/i;

/**
 * Plays a land each turn and passes until Alice has six untapped lands and a
 * Chalice to cast, then taps them. Returns the Chalice id, or undefined if
 * the game ends first.
 */
async function tapSixForChalice(gameId: string, aliceId: string): Promise<number | undefined> {
	for (let stop = 0; stop < MAX_PRIORITY_STOPS; stop++) {
		const [state, options] = await Promise.all([
			getState(gameId, aliceId),
			getPlayerOptions(gameId, aliceId),
		]);
		if (state.status === 'FINISHED' || !state.priorityPlayerId) return undefined;
		if (state.priorityPlayerId !== aliceId) {
			await passPriority(gameId, state.priorityPlayerId);
			continue;
		}

		const actions = options.actions ?? [];
		const playLand = findAction(actions, 'PLAY_LAND');
		if (playLand) {
			await submitAction(gameId, aliceId, { playLand: { objectId: playLand.objectId! } });
			continue;
		}

		const chaliceIds = new Set(
			(state.hand ?? []).filter((card) => card.name === CHALICE).map((card) => card.objectId),
		);
		const cast = findAllActions(actions, 'CAST_SPELL').find((action) =>
			chaliceIds.has(action.objectId),
		);
		const untappedLands = findAllActions(actions, 'ACTIVATE_MANA_ABILITY');

		// CR 106.4: mana empties from the pool when a step ends, so Alice taps
		// only when the cast and the whole payment are available.
		if (!cast || untappedLands.length < MANA_NEEDED) {
			await passPriority(gameId, aliceId);
			continue;
		}

		for (const land of untappedLands.slice(0, MANA_NEEDED)) {
			await submitAction(gameId, aliceId, {
				activateManaAbility: { objectId: land.objectId!, abilityIndex: land.abilityIndex! },
			});
		}
		return cast.objectId!;
	}
	return undefined;
}

function xPayment(x: number): SymbolPaymentEntry[] {
	const forX = { paidWith: Array.from({ length: x }, () => COLORLESS) };
	return [forX, forX];
}

function chargeCounters(state: GetGameStateCommandOutput, objectId: number): number | undefined {
	const chalice = state.battlefield?.find((permanent) => permanent.objectId === objectId);
	if (!chalice) return undefined;
	return (chalice.counters ?? [])
		.filter((counter) => CHARGE_COUNTER.test(counter.counterType ?? ''))
		.reduce((sum, counter) => sum + (counter.count ?? 0), 0);
}

/**
 * Passes priority until the Chalice is on the battlefield, and returns its
 * charge counters.
 */
async function resolveChalice(gameId: string, chaliceId: number): Promise<number | undefined> {
	for (let stop = 0; stop < MAX_PRIORITY_STOPS; stop++) {
		const state = await getState(gameId);
		const counters = chargeCounters(state, chaliceId);
		if (counters !== undefined) return counters;
		if (state.status === 'FINISHED' || !state.priorityPlayerId) return undefined;
		await passPriority(gameId, state.priorityPlayerId);
	}
	return undefined;
}

describe('X spells', () => {
	const games: { gameId: string; players: string[] }[] = [];

	afterAll(async () => {
		for (const { gameId, players } of games) await cleanupGame(gameId, players);
	});

	it(
		'reads X from the mana paid for {X} and puts X charge counters on Chalice',
		async () => {
			const { gameId, aliceId, bobId } = await setupGame(DECK);
			games.push({ gameId, players: [aliceId, bobId] });

			const chaliceId = await tapSixForChalice(gameId, aliceId);
			expect(chaliceId).toBeDefined();

			await submitAction(gameId, aliceId, {
				castSpell: { objectId: chaliceId!, manaPayment: xPayment(X), targets: [] },
			});
			expect((await getState(gameId, aliceId)).pendingDecision).toBeUndefined();

			expect(await resolveChalice(gameId, chaliceId!)).toBe(X);
		},
		TEST_TIMEOUT_MS,
	);

	it(
		'asks for X when the payment puts no mana on {X}',
		async () => {
			const { gameId, aliceId, bobId } = await setupGame(DECK);
			games.push({ gameId, players: [aliceId, bobId] });

			const chaliceId = await tapSixForChalice(gameId, aliceId);
			expect(chaliceId).toBeDefined();

			await submitAction(gameId, aliceId, {
				castSpell: { objectId: chaliceId!, manaPayment: xPayment(0), targets: [] },
			});
			const decision = (await getState(gameId, aliceId)).pendingDecision;
			expect(decision?.playerId).toBe(aliceId);
			expect(decision?.decision?.chooseNumber).toEqual({ min: 0, max: X });

			await submitAction(gameId, aliceId, { makeChoice: { chooseNumber: { value: X } } });

			expect(await resolveChalice(gameId, chaliceId!)).toBe(X);
		},
		TEST_TIMEOUT_MS,
	);
});
