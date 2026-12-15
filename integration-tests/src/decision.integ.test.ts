import { GetLegalActionsCommand, type LegalAction, type SpellTarget } from '@mtg-server/client';

import {
	advanceToPrecombatMain,
	cleanupGame,
	findAllActions,
	findAction,
	getLegalActions,
	getState,
	passPriority,
	playerTokenOf,
	setupGame,
	submitAction,
} from './game-helpers';
import { createClient } from './test-helpers';

/// Mind Rot makes the target player discard two cards, which is the shortest
/// route to a ChooseObjects decision through the public API.
const DECK = [
	{ cardName: 'Mind Rot', count: 30 },
	{ cardName: 'Swamp', count: 30 },
];

const MAX_TURNS = 40;
const BLACK_MANA = 'BLACK' as const;

function genericAmount(symbol: string): number {
	const amount = Number(symbol.replace(/[{}]/g, ''));
	return Number.isNaN(amount) ? 1 : amount;
}

function objectTarget(objectId: number): SpellTarget {
	return { object: { objectId } };
}

async function passUntilDecision(
	gameId: string,
	deciderId: string,
	maxPasses = 20,
): Promise<boolean> {
	for (let i = 0; i < maxPasses; i++) {
		const view = await getState(gameId, deciderId);
		if (view.pendingDecision) return true;

		const state = await getState(gameId);
		if (state.status === 'FINISHED' || !state.priorityPlayerId) return false;
		await passPriority(gameId, state.priorityPlayerId);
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

	it('asks the target player to discard, exposes the decision only to them, and accepts the answer', async () => {
		const setup = await setupGame(DECK);
		gameId = setup.gameId;
		aliceId = setup.aliceId;
		bobId = setup.bobId;

		await advanceToPrecombatMain(gameId);

		let cast = false;
		let tapped = 0;
		for (let turn = 0; turn < MAX_TURNS && !cast; turn++) {
			const state = await getState(gameId, aliceId);
			if (state.status === 'FINISHED') break;
			if (state.priorityPlayerId !== aliceId) {
				if (state.priorityPlayerId) await passPriority(gameId, state.priorityPlayerId);
				continue;
			}

			const actions = await getLegalActions(gameId, aliceId);
			const mindRot = (state.hand ?? []).find((card) => card.name === 'Mind Rot');
			const playLand = findAction(actions, 'PLAY_LAND');
			const castMindRot = findAllActions(actions, 'CAST_SPELL').find(
				(action) => action.objectId === mindRot?.objectId,
			);

			const totalCost = (castMindRot?.manaCost ?? []).reduce(
				(sum, symbol) => sum + genericAmount(symbol),
				0,
			);
			if (castMindRot && tapped >= totalCost) {
				const payment = (castMindRot.manaCost ?? []).map((symbol) => ({
					paidWith: Array.from({ length: genericAmount(symbol) }, () => BLACK_MANA),
				}));
				await submitAction(gameId, aliceId, {
					castSpell: {
						objectId: castMindRot.objectId!,
						manaPayment: payment,
						targets: [{ player: { playerId: bobId } }],
					},
				});
				cast = true;
				continue;
			}

			const manaAbility = findAction(actions, 'ACTIVATE_MANA_ABILITY');
			if (mindRot && manaAbility) {
				await submitAction(gameId, aliceId, {
					activateManaAbility: {
						objectId: manaAbility.objectId!,
						abilityIndex: manaAbility.abilityIndex!,
					},
				});
				tapped += 1;
				continue;
			}

			if (playLand) {
				await submitAction(gameId, aliceId, {
					playLand: { objectId: playLand.objectId! },
				});
				continue;
			}

			tapped = 0;
			await passPriority(gameId, aliceId);
		}

		expect(cast).toBe(true);
		expect(await passUntilDecision(gameId, bobId)).toBe(true);

		const bobView = await getState(gameId, bobId);
		const decision = bobView.pendingDecision!;
		expect(decision.playerId).toBe(bobId);
		const objects = decision.decision?.chooseObjects;
		expect(objects).toBeDefined();
		expect(objects!.min).toBe(2);
		expect(objects!.max).toBe(2);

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
			(aliceLegal.actions ?? []).some((action: LegalAction) => action.actionType === 'MAKE_CHOICE'),
		).toBe(false);

		const handSizeBefore = bobView.hand?.length ?? 0;
		const chosen = (objects!.legalTargets ?? [])
			.filter((target) => target.object !== undefined)
			.slice(0, 2)
			.map((target) => objectTarget(target.object!.objectId!));
		expect(chosen).toHaveLength(2);

		await submitAction(gameId, bobId, {
			makeChoice: { chooseObjects: { targets: chosen } },
		});

		const after = await getState(gameId, bobId);
		expect(after.pendingDecision).toBeUndefined();
		expect(after.hand?.length).toBe(handSizeBefore - 2);
		const bobGraveyard = after.graveyards?.find((entry) => entry.playerId === bobId);
		expect(bobGraveyard?.cards?.length ?? 0).toBeGreaterThanOrEqual(2);
	}, 120000);
});
