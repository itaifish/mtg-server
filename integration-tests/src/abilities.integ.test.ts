import {
	cleanupGame,
	findAllActions,
	getLegalActions,
	getState,
	passPriority,
	setupGame,
	submitAction,
} from './game-helpers';

const ARID_MESA = 'Arid Mesa';
const MOUNTAIN = 'Mountain';

/**
 * Every card is an Arid Mesa or a Mountain, so each player has a land to play
 * every turn, and the search of a Mesa always finds a Mountain.
 */
const DECK = [
	{ cardName: ARID_MESA, count: 30 },
	{ cardName: MOUNTAIN, count: 30 },
];

/**
 * A game of two 60-card decks ends in fewer priority stops than this, so the
 * cap only ends a loop that makes no progress.
 */
const MAX_PRIORITY_STOPS = 5000;
const STARTING_LIFE = 20;
const FETCH_LIFE_COST = 1;

/**
 * Plays a land when the player can, a Mesa before a Mountain. A player who
 * plays a land every turn never has to discard in the cleanup step. Returns
 * false if no land can be played.
 */
async function playLand(gameId: string, playerId: string): Promise<boolean> {
	const actions = await getLegalActions(gameId, playerId);
	const landIds = new Set(findAllActions(actions, 'PLAY_LAND').map((action) => action.objectId));
	const state = await getState(gameId, playerId);
	const lands = (state.hand ?? []).filter((card) => landIds.has(card.objectId));
	const land = lands.find((card) => card.name === ARID_MESA) ?? lands[0];
	if (!land) return false;

	await submitAction(gameId, playerId, { playLand: { objectId: land.objectId } });
	return true;
}

describe('activated abilities', () => {
	let gameId: string;
	let aliceId: string;
	let bobId: string;

	afterAll(async () => {
		if (gameId) await cleanupGame(gameId, [aliceId, bobId]);
	});

	it('activates a fetch land and answers the search decision', async () => {
		const setup = await setupGame(DECK);
		gameId = setup.gameId;
		aliceId = setup.aliceId;
		bobId = setup.bobId;

		let searched = false;
		for (let stop = 0; stop < MAX_PRIORITY_STOPS && !searched; stop++) {
			const state = await getState(gameId, aliceId);
			if (state.status === 'FINISHED') break;

			if (state.pendingDecision) {
				const { playerId, decision } = state.pendingDecision;
				const options = decision?.chooseMode?.options;
				if (playerId !== aliceId || !options) {
					throw new Error(`unexpected decision: ${JSON.stringify(state.pendingDecision)}`);
				}
				const mountain = options.findIndex((option) => option.label === MOUNTAIN);
				expect(mountain).toBeGreaterThanOrEqual(0);
				await submitAction(gameId, aliceId, {
					makeChoice: { chooseMode: { indices: [mountain] } },
				});
				searched = true;
				continue;
			}

			const priorityId = state.priorityPlayerId;
			if (!priorityId) break;
			if (await playLand(gameId, priorityId)) continue;

			const activate =
				priorityId === aliceId
					? findAllActions(await getLegalActions(gameId, aliceId), 'ACTIVATE_ABILITY')[0]
					: undefined;
			if (activate) {
				expect(activate.costs?.map((cost) => cost.kind)).toEqual([
					'TAP',
					'PAY_LIFE',
					'SACRIFICE_SELF',
				]);
				await submitAction(gameId, aliceId, {
					activateAbility: {
						objectId: activate.objectId!,
						abilityIndex: activate.abilityIndex!,
					},
				});
				continue;
			}

			await passPriority(gameId, priorityId);
		}

		expect(searched).toBe(true);
		const state = await getState(gameId, aliceId);
		const alice = state.players?.find((player) => player.playerId === aliceId);
		const names = (state.battlefield ?? [])
			.filter((permanent) => permanent.controller === aliceId)
			.map((permanent) => permanent.name);
		// CR 701.21a: the Mesa was sacrificed, and the search found a Mountain.
		expect(names).toContain(MOUNTAIN);
		expect(names).not.toContain(ARID_MESA);
		expect(alice?.lifeTotal).toBe(STARTING_LIFE - FETCH_LIFE_COST);
	});
});
