import type { CardInfo, LegalAction, PermanentInfo, SpellTarget } from '@mtg-server/client';

import { planCast } from './cast-plan';
import {
	answerDecisionIn,
	castWithPlan,
	cleanupGame,
	decidingPlayer,
	findAction,
	getState,
	passPriority,
	setupMatch,
	submitAction,
	viewGame,
	type GameSetup,
	type GameView,
} from './game-helpers';
import { manaSourcesIn, unrestrictedCounts } from './mana-plan';
import { timeoutForRoundTrips } from './test-helpers';

const RAL = 'Ral, Monsoon Mage';
const LEYLINE_PRODIGY = 'Ral, Leyline Prodigy';
const RITUAL = 'Desperate Ritual';
const MOUNTAIN = 'Mountain';
const TRANSFORM_PROMPT =
	'You won the flip. Exile Ral and return him to the battlefield transformed?';
const ILLEGAL_ACTION = 'IllegalActionError';
/** CR 601.2c: Ral's -2 deals 2 damage divided among one or two targets. */
const RAL_DAMAGE = 2;
const MINUS_TWO_FEWEST = 1;
const MINUS_TWO_MOST = 2;
const STARTING_LIFE = 20;
const FINISHED = 'FINISHED';

/**
 * Alice draws Ral and Rituals early, and each Ritual she casts on her turn
 * with Ral out flips a coin that can transform him. Ral makes a Ritual cost
 * {R} and the Ritual adds {R}{R}{R}, so one Mountain casts every Ritual in
 * her hand, and she flips once for each. No format rules apply, so the deck
 * has more than four of each.
 */
const ALICE_DECK = {
	decklist: [
		{ cardName: RAL, count: 10 },
		{ cardName: RITUAL, count: 30 },
		{ cardName: MOUNTAIN, count: 20 },
	],
	sideboard: [],
};
/** Bob plays a land every turn and casts nothing, so he never discards. */
const BOB_DECK = { decklist: [{ cardName: MOUNTAIN, count: 60 }], sideboard: [] };

/**
 * A lost flip costs Alice 1 life, so the game ends before Ral transforms
 * only when she loses her first 20 flips (1 in 2^20). Under a pinned
 * MTG_GAME_SEED every run is the same game. The cap only ends a game that
 * makes no progress.
 */
const MAX_STEPS = 3000;
const TEST_TIMEOUT_MS = timeoutForRoundTrips(2 * MAX_STEPS);

function alices(view: GameView, aliceId: string, name: string): PermanentInfo | undefined {
	return (view.state.battlefield ?? []).find(
		(card) => card.controller === aliceId && card.name === name,
	);
}

function cardName(hand: CardInfo[], objectId: number | undefined): string | undefined {
	return hand.find((card) => card.objectId === objectId)?.name;
}

/**
 * The spell Alice casts now: Ral when he is not out, and a Ritual on her
 * turn while the front face of Ral is out.
 */
function nextSpell(view: GameView, aliceId: string): string | undefined {
	if (alices(view, aliceId, LEYLINE_PRODIGY)) return undefined;
	if (!alices(view, aliceId, RAL)) return RAL;
	return view.state.activePlayerId === aliceId ? RITUAL : undefined;
}

async function castNext(
	{ gameId, aliceId, bobId }: GameSetup,
	view: GameView,
	actions: LegalAction[],
): Promise<boolean> {
	const wanted = nextSpell(view, aliceId);
	if (!wanted) return false;
	const hand = (await getState(gameId, aliceId)).hand ?? [];
	const alice = (view.state.players ?? []).find((player) => player.playerId === aliceId);
	const pool = unrestrictedCounts(alice?.manaPool);
	const sources = manaSourcesIn(actions);
	const spells = actions
		.filter((action) => action.actionType === 'CAST_SPELL')
		.filter((action) => cardName(hand, action.objectId) === wanted);
	for (const spell of spells) {
		const cast = planCast(spell, bobId, view.state.battlefield ?? [], pool, sources);
		if (!cast) continue;
		await castWithPlan(gameId, aliceId, spell, cast.plan, cast.targets);
		return true;
	}
	return false;
}

async function playLand(
	gameId: string,
	playerId: string,
	actions: LegalAction[],
): Promise<boolean> {
	const land = findAction(actions, 'PLAY_LAND');
	if (!land) return false;
	await submitAction(gameId, playerId, { playLand: { objectId: land.objectId! } });
	return true;
}

function minusTwoOf(actions: LegalAction[]): LegalAction | undefined {
	return actions.find(
		(action) =>
			action.actionType === 'ACTIVATE_ABILITY' &&
			(action.targetRequirements ?? []).length === MINUS_TWO_MOST,
	);
}

/**
 * Plays until Alice can activate the -2 of Ral, Leyline Prodigy, and
 * returns that listed action.
 */
async function untilMinusTwo(setup: GameSetup): Promise<LegalAction> {
	const { gameId, aliceId, bobId } = setup;
	for (let step = 0; step < MAX_STEPS; step++) {
		const view = await viewGame(gameId, [aliceId, bobId]);
		if (view.state.status === FINISHED) {
			const lives = (view.state.players ?? []).map((player) => player.lifeTotal);
			throw new Error(`game ${gameId} ended before Ral's -2 with life totals ${lives}`);
		}
		const decider = decidingPlayer(view);
		if (decider) {
			const pending = view.options.get(decider)!.pendingDecision!;
			if (decider === aliceId && pending.prompt === TRANSFORM_PROMPT) {
				await submitAction(gameId, aliceId, { makeChoice: { yesNo: { value: true } } });
			} else {
				await answerDecisionIn(gameId, view, decider);
			}
			continue;
		}
		const priorityId = view.state.priorityPlayerId;
		if (!priorityId) throw new Error(`no player has priority in game ${gameId}`);
		const actions = view.options.get(priorityId)?.actions ?? [];
		if (priorityId === aliceId) {
			const minusTwo = minusTwoOf(actions);
			if (minusTwo) return minusTwo;
			if (await castNext(setup, view, actions)) continue;
		}
		if (await playLand(gameId, priorityId, actions)) continue;
		await passPriority(gameId, priorityId);
	}
	throw new Error(`Ral did not transform in game ${gameId} within ${MAX_STEPS} steps`);
}

async function resolveStack(gameId: string, playerIds: string[]): Promise<void> {
	for (let step = 0; step < MAX_STEPS; step++) {
		const state = await getState(gameId);
		if ((state.stack ?? []).length === 0) return;
		const priorityId = state.priorityPlayerId;
		if (!priorityId || !playerIds.includes(priorityId)) return;
		await passPriority(gameId, priorityId);
	}
}

describe("Ral, Leyline Prodigy's -2", () => {
	let gameId: string;
	let aliceId: string;
	let bobId: string;

	afterAll(async () => {
		if (gameId) await cleanupGame(gameId, [aliceId, bobId]);
	});

	it(
		'is listed with one as its fewest targets, refused with none and activated with one',
		async () => {
			const setup = await setupMatch(ALICE_DECK, BOB_DECK);
			gameId = setup.gameId;
			aliceId = setup.aliceId;
			bobId = setup.bobId;

			const minusTwo = await untilMinusTwo(setup);
			expect(minusTwo.fewestTargets).toBe(MINUS_TWO_FEWEST);
			const activation = (targets: SpellTarget[]) =>
				submitAction(gameId, aliceId, {
					activateAbility: {
						objectId: minusTwo.objectId!,
						abilityIndex: minusTwo.abilityIndex!,
						targets,
					},
				});

			await expect(activation([])).rejects.toMatchObject({ name: ILLEGAL_ACTION });
			await activation([{ player: { playerId: bobId } }]);
			await resolveStack(gameId, [aliceId, bobId]);

			const state = await getState(gameId);
			const bob = (state.players ?? []).find((player) => player.playerId === bobId);
			expect(bob?.lifeTotal).toBe(STARTING_LIFE - RAL_DAMAGE);
		},
		TEST_TIMEOUT_MS,
	);
});
