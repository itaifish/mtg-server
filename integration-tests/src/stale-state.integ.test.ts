import { GetLegalActionsCommand, ListGamesCommand, SubmitActionCommand } from '@mtg-server/client';

import {
	advanceToPrecombatMain,
	cleanupGame,
	getState,
	playerTokenOf,
	setupGame,
} from './game-helpers';
import type { GameSetup } from './game-helpers';
import { createClient } from './test-helpers';

const client = createClient();

const LAND_DECK = [{ cardName: 'Island', count: 40 }];
const STALE_STATE = { name: 'IllegalActionError', message: expect.stringMatching(/^stale state/) };
const VALIDATION = { name: 'ValidationException' };
const MAX_SEARCH_LENGTH = 64;

describe('Expected action count', () => {
	let game: GameSetup;

	beforeAll(async () => {
		game = await setupGame(LAND_DECK);
		await advanceToPrecombatMain(game.gameId);
	});

	afterAll(async () => {
		await cleanupGame(game.gameId, [game.aliceId, game.bobId]);
	});

	async function priorityHolder(): Promise<{ playerId: string; actionCount: number }> {
		const state = await getState(game.gameId);
		return { playerId: state.priorityPlayerId!, actionCount: state.actionCount! };
	}

	it('legal actions carry the action count they were computed on', async () => {
		const { playerId, actionCount } = await priorityHolder();
		const result = await client.send(
			new GetLegalActionsCommand({
				gameId: game.gameId,
				playerId,
				playerToken: playerTokenOf(playerId),
			}),
		);
		expect(result.actionCount).toBe(actionCount);
	});

	it('refuses an action sent for an older state and leaves the game unchanged', async () => {
		const { playerId, actionCount } = await priorityHolder();
		await expect(
			client.send(
				new SubmitActionCommand({
					gameId: game.gameId,
					playerId,
					playerToken: playerTokenOf(playerId),
					action: { passPriority: {} },
					expectedActionCount: actionCount - 1,
				}),
			),
		).rejects.toMatchObject(STALE_STATE);
		expect((await getState(game.gameId)).actionCount).toBe(actionCount);
	});

	it('applies an action sent for the current state', async () => {
		const { playerId, actionCount } = await priorityHolder();
		const result = await client.send(
			new SubmitActionCommand({
				gameId: game.gameId,
				playerId,
				playerToken: playerTokenOf(playerId),
				action: { passPriority: {} },
				expectedActionCount: actionCount,
			}),
		);
		expect(result.actionCount).toBeGreaterThan(actionCount);
	});
});

describe('ListGames search', () => {
	it('refuses a search over the length limit', async () => {
		await expect(
			client.send(new ListGamesCommand({ search: 'x'.repeat(MAX_SEARCH_LENGTH + 1) })),
		).rejects.toMatchObject(VALIDATION);
	});
});
