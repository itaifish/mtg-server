import {
	cleanupGame,
	findAllActions,
	findAction,
	getLegalActions,
	getState,
	passPriority,
	setupGame,
	submitAction,
} from './game-helpers';

const DECK = [
	{ cardName: 'Arid Mesa', count: 4 },
	{ cardName: 'Mountain', count: 28 },
	{ cardName: 'Plains', count: 28 },
];

const MAX_ACTIONS = 200;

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
		for (let step = 0; step < MAX_ACTIONS && !searched; step++) {
			const state = await getState(gameId, aliceId);
			if (state.status === 'FINISHED') break;

			if (state.pendingDecision) {
				const decision = state.pendingDecision.decision!;
				if (!('chooseMode' in decision)) {
					throw new Error(`unexpected decision: ${JSON.stringify(decision)}`);
				}
				await submitAction(gameId, aliceId, {
					makeChoice: { chooseMode: { indices: [0] } },
				});
				searched = true;
				continue;
			}

			if (state.priorityPlayerId !== aliceId) {
				if (state.priorityPlayerId) await passPriority(gameId, state.priorityPlayerId);
				continue;
			}

			const actions = await getLegalActions(gameId, aliceId);
			const activate = findAllActions(actions, 'ACTIVATE_ABILITY').find(
				(action) => action.objectId !== undefined,
			);
			if (activate) {
				await submitAction(gameId, aliceId, {
					activateAbility: {
						objectId: activate.objectId!,
						abilityIndex: activate.abilityIndex!,
					},
				});
				continue;
			}

			const mesa = (state.hand ?? []).find((card) => card.name === 'Arid Mesa');
			const playLand = findAction(actions, 'PLAY_LAND');
			if (mesa && playLand) {
				await submitAction(gameId, aliceId, {
					playLand: { objectId: mesa.objectId },
				});
				continue;
			}

			await passPriority(gameId, aliceId);
		}

		expect(searched).toBe(true);
		const state = await getState(gameId, aliceId);
		const names = (state.battlefield ?? []).map((permanent) => permanent.name);
		expect(names).toContain('Mountain');
		expect(names).not.toContain('Arid Mesa');
	});
});
