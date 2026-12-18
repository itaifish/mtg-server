import { GetLegalActionsCommand, type LegalAction, type SpellTarget } from '@mtg-server/client';

import {
	cleanupGame,
	findAllActions,
	findAction,
	getPlayerOptions,
	getState,
	passPriority,
	playerTokenOf,
	setupGame,
	submitAction,
} from './game-helpers';
import { createClient, timeoutForRoundTrips } from './test-helpers';

const MIND_ROT = 'Mind Rot';

/**
 * Mind Rot makes the target player discard two cards, which is the shortest
 * route to a ChooseObjects decision through the public API. Every card is a
 * Swamp or a Mind Rot, so every draw is a land or the spell, and the cast loop
 * runs until Alice has both.
 */
const DECK = [
	{ cardName: 'Swamp', count: 40 },
	{ cardName: MIND_ROT, count: 20 },
];

/**
 * A game of two 60-card decks ends in fewer priority stops than this, so the
 * cap only ends a loop that makes no progress.
 */
const MAX_PRIORITY_STOPS = 5000;
/** About twice the most a run has taken. */
const TEST_TIMEOUT_MS = timeoutForRoundTrips(500);
const BLACK_MANA = 'BLACK' as const;
const DISCARD_COUNT = 2;
/** Mind Rot's prompt, which a cleanup discard to hand size does not share. */
const MIND_ROT_PROMPT = `Choose ${DISCARD_COUNT} card(s) to discard`;
/** CR 107.4b: a generic mana symbol such as `{2}`. */
const GENERIC_SYMBOL = /^\{(\d+)\}$/;
const MANA_PER_COLORED_SYMBOL = 1;

function manaInSymbol(symbol: string): number {
	const generic = GENERIC_SYMBOL.exec(symbol);
	return generic ? Number(generic[1]) : MANA_PER_COLORED_SYMBOL;
}

function objectTarget(objectId: number): SpellTarget {
	return { object: { objectId } };
}

/**
 * Plays a land each turn and passes until the caster can pay for a Mind Rot,
 * then casts it at the target player. Returns false if the game ends first.
 */
async function castMindRot(gameId: string, casterId: string, targetId: string): Promise<boolean> {
	for (let stop = 0; stop < MAX_PRIORITY_STOPS; stop++) {
		const [state, options] = await Promise.all([
			getState(gameId, casterId),
			getPlayerOptions(gameId, casterId),
		]);
		if (state.status === 'FINISHED' || !state.priorityPlayerId) return false;
		if (state.priorityPlayerId !== casterId) {
			await passPriority(gameId, state.priorityPlayerId);
			continue;
		}

		const actions = options.actions ?? [];
		const playLand = findAction(actions, 'PLAY_LAND');
		if (playLand) {
			await submitAction(gameId, casterId, { playLand: { objectId: playLand.objectId! } });
			continue;
		}

		const mindRotIds = new Set(
			(state.hand ?? []).filter((card) => card.name === MIND_ROT).map((card) => card.objectId),
		);
		const cast = findAllActions(actions, 'CAST_SPELL').find((action) =>
			mindRotIds.has(action.objectId),
		);
		const untappedLands = findAllActions(actions, 'ACTIVATE_MANA_ABILITY');
		const cost = cast?.manaCost ?? [];
		const manaNeeded = cost.reduce((sum, symbol) => sum + manaInSymbol(symbol), 0);

		// CR 106.4: mana empties from the pool when a step ends, and the land
		// that made it stays tapped for the turn. The server offers the cast
		// before the pool can pay for it, and offers the mana abilities in
		// every step, so the caster taps only when both the cast and the
		// whole payment are available.
		if (!cast || untappedLands.length < manaNeeded) {
			await passPriority(gameId, casterId);
			continue;
		}

		for (const land of untappedLands.slice(0, manaNeeded)) {
			await submitAction(gameId, casterId, {
				activateManaAbility: { objectId: land.objectId!, abilityIndex: land.abilityIndex! },
			});
		}
		await submitAction(gameId, casterId, {
			castSpell: {
				objectId: cast.objectId!,
				manaPayment: cost.map((symbol) => ({
					paidWith: Array.from({ length: manaInSymbol(symbol) }, () => BLACK_MANA),
				})),
				targets: [{ player: { playerId: targetId } }],
			},
		});
		return true;
	}
	return false;
}

async function passUntilDecision(
	gameId: string,
	deciderId: string,
	maxPasses = 20,
): Promise<boolean> {
	for (let i = 0; i < maxPasses; i++) {
		const view = await getState(gameId, deciderId);
		if (view.pendingDecision) return true;

		if (view.status === 'FINISHED' || !view.priorityPlayerId) return false;
		await passPriority(gameId, view.priorityPlayerId);
	}
	return false;
}

describe('decisions', () => {
	let gameId: string;
	let aliceId: string;
	let bobId: string;

	afterAll(async () => {
		if (gameId) await cleanupGame(gameId, [aliceId, bobId]);
	});

	it(
		'asks the target player to discard, exposes the decision only to them, and accepts the answer',
		async () => {
			const setup = await setupGame(DECK);
			gameId = setup.gameId;
			aliceId = setup.aliceId;
			bobId = setup.bobId;

			expect(await castMindRot(gameId, aliceId, bobId)).toBe(true);
			expect(await passUntilDecision(gameId, bobId)).toBe(true);

			const bobView = await getState(gameId, bobId);
			const decision = bobView.pendingDecision!;
			expect(decision.playerId).toBe(bobId);
			expect(decision.prompt).toBe(MIND_ROT_PROMPT);
			const objects = decision.decision?.chooseObjects;
			expect(objects).toBeDefined();
			expect(objects!.min).toBe(DISCARD_COUNT);
			expect(objects!.max).toBe(DISCARD_COUNT);

			const aliceView = await getState(gameId, aliceId);
			expect(aliceView.pendingDecision).toBeUndefined();
			const anonymousView = await getState(gameId);
			expect(anonymousView.pendingDecision).toBeUndefined();

			const client = createClient();
			const bobLegal = await client.send(
				new GetLegalActionsCommand({
					gameId,
					playerId: bobId,
					playerToken: playerTokenOf(bobId),
				}),
			);
			expect(bobLegal.pendingDecision?.playerId).toBe(bobId);
			expect(
				(bobLegal.actions ?? []).some((action: LegalAction) => action.actionType === 'MAKE_CHOICE'),
			).toBe(true);

			const aliceLegal = await client.send(
				new GetLegalActionsCommand({
					gameId,
					playerId: aliceId,
					playerToken: playerTokenOf(aliceId),
				}),
			);
			expect(aliceLegal.pendingDecision).toBeUndefined();
			expect(
				(aliceLegal.actions ?? []).some(
					(action: LegalAction) => action.actionType === 'MAKE_CHOICE',
				),
			).toBe(false);

			const handSizeBefore = bobView.hand?.length ?? 0;
			const chosen = (objects!.legalTargets ?? [])
				.filter((target) => target.object !== undefined)
				.slice(0, DISCARD_COUNT)
				.map((target) => objectTarget(target.object!.objectId!));
			expect(chosen).toHaveLength(DISCARD_COUNT);

			await submitAction(gameId, bobId, {
				makeChoice: { chooseObjects: { targets: chosen } },
			});

			const after = await getState(gameId, bobId);
			expect(after.pendingDecision).toBeUndefined();
			expect(after.hand?.length).toBe(handSizeBefore - DISCARD_COUNT);
			const bobGraveyard = after.graveyards?.find((entry) => entry.playerId === bobId);
			expect(bobGraveyard?.cards?.length ?? 0).toBeGreaterThanOrEqual(DISCARD_COUNT);
		},
		TEST_TIMEOUT_MS,
	);
});
