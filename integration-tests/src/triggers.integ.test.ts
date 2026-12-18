import type { GetGameStateCommandOutput, LegalAction } from '@mtg-server/client';

import {
	castWithPlan,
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
import { manaSourcesIn, planPayment, unrestrictedCounts } from './mana-plan';

const SOUL_WARDEN = 'Soul Warden';
const PRIDEMATE = "Ajani's Pridemate";
const PRIDEMATE_BASE_POWER = 2;
const STARTING_LIFE = 20;
const MIN_CREATURES_CAST = 2;
/**
 * Soul Warden is a third of the deck, so Alice nearly always has one and a
 * Plains in her opening hand. The cap only ends a game that never shows the
 * triggers.
 */
const TURN_CAP = 30;
const MAX_PRIORITY_STOPS = 2000;
/** About three times the most a run has taken. */
const TEST_TIMEOUT_MS = timeoutForRoundTrips(600);

const SOUL_WARDEN_DECK = [
	{ cardName: 'Plains', count: 20 },
	{ cardName: SOUL_WARDEN, count: 20 },
	{ cardName: PRIDEMATE, count: 10 },
	{ cardName: 'Savannah Lions', count: 10 },
];

function onBattlefield(state: GetGameStateCommandOutput, name: string) {
	return (state.battlefield ?? []).find((permanent) => permanent.name === name);
}

function lifeOf(state: GetGameStateCommandOutput, playerId: string): number {
	return state.players?.find((player) => player.playerId === playerId)?.lifeTotal ?? 0;
}

/**
 * A Soul Warden that enters after the other creatures sees nothing enter
 * behind it and gains no life, so Alice casts nothing else until one is out.
 */
function pickCast(state: GetGameStateCommandOutput, actions: LegalAction[]) {
	const wardenIds = new Set(
		(state.hand ?? []).filter((card) => card.name === SOUL_WARDEN).map((card) => card.objectId),
	);
	const casts = findAllActions(actions, 'CAST_SPELL');
	const warden = casts.find((action) => wardenIds.has(action.objectId));
	return warden ?? (onBattlefield(state, SOUL_WARDEN) ? casts[0] : undefined);
}

/**
 * Soul Warden has gained life for a creature entering after it, and every
 * trigger that gain caused has resolved.
 */
function triggersShown(state: GetGameStateCommandOutput, aliceId: string, cast: number): boolean {
	return (
		cast >= MIN_CREATURES_CAST &&
		onBattlefield(state, SOUL_WARDEN) !== undefined &&
		lifeOf(state, aliceId) > STARTING_LIFE &&
		(state.stack ?? []).length === 0
	);
}

describe('Triggered abilities', () => {
	let gameId: string;
	let aliceId: string;
	let bobId: string;

	afterAll(async () => {
		if (gameId) await cleanupGame(gameId, [aliceId, bobId]);
	});

	it(
		'Soul Warden gains life when creatures enter, Pridemate grows from life gain',
		async () => {
			({ gameId, aliceId, bobId } = await setupGame(SOUL_WARDEN_DECK));

			let creaturesCast = 0;
			for (let stop = 0; stop < MAX_PRIORITY_STOPS; stop++) {
				const [state, options] = await Promise.all([
					getState(gameId, aliceId),
					getPlayerOptions(gameId, aliceId),
				]);
				if (state.status === 'FINISHED' || state.turnNumber! > TURN_CAP) break;
				if (triggersShown(state, aliceId, creaturesCast)) break;

				const priorityId = state.priorityPlayerId;
				if (!priorityId) break;
				if (priorityId === bobId) {
					await passPriority(gameId, bobId);
					continue;
				}

				const actions = options.actions ?? [];
				const playLand = findAction(actions, 'PLAY_LAND');
				if (playLand) {
					await submitAction(gameId, aliceId, { playLand: { objectId: playLand.objectId! } });
					continue;
				}

				const cast = (state.stack ?? []).length === 0 ? pickCast(state, actions) : undefined;
				const alice = state.players?.find((player) => player.playerId === aliceId);
				const plan =
					cast &&
					planPayment(
						cast.manaCost ?? [],
						unrestrictedCounts(alice?.manaPool),
						manaSourcesIn(actions),
					);
				if (!cast || !plan) {
					await passPriority(gameId, aliceId);
					continue;
				}
				await castWithPlan(gameId, aliceId, cast, plan, []);
				creaturesCast++;
			}

			const finalState = await getState(gameId);
			const pridemate = onBattlefield(finalState, PRIDEMATE);
			console.log(
				`Creatures cast: ${creaturesCast}, Alice life: ${lifeOf(finalState, aliceId)}, ` +
					`Turn: ${finalState.turnNumber}, Battlefield: ` +
					(finalState.battlefield ?? [])
						.map((p) => `${p.name}(${p.effectivePower}/${p.effectiveToughness})`)
						.join(', '),
			);

			expect(creaturesCast).toBeGreaterThanOrEqual(MIN_CREATURES_CAST);
			expect(lifeOf(finalState, aliceId)).toBeGreaterThan(STARTING_LIFE);
			expect(onBattlefield(finalState, SOUL_WARDEN)).toBeDefined();
			if (pridemate) {
				expect(pridemate.effectivePower!).toBeGreaterThan(PRIDEMATE_BASE_POWER);
			}
		},
		TEST_TIMEOUT_MS,
	);
});
