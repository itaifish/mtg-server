import { randomUUID } from 'node:crypto';
import {
	CreateGameCommand,
	JoinGameCommand,
	LeaveGameCommand,
	ListGamesCommand,
	GetGameStateCommand,
	SetReadyCommand,
} from '@mtg-server/client';
import { createClient, isLocal } from './test-helpers';
import { BOROS_ENERGY } from './decks';

const client = createClient();

const SIMPLE_DECK = [
	{ cardName: 'Forest', count: 17 },
	{ cardName: 'Grizzly Bears', count: 13 },
];

const BANNED_MODERN_DECK = [
	{ cardName: 'Mountain', count: 59 },
	{ cardName: 'Simian Spirit Guide', count: 1 },
];

describe('ListGames', () => {
	it('lists created games', async () => {
		// Other suites create games in parallel, so an unfiltered first page can
		// already be full of newer games.
		const gameName = `Listed ${randomUUID()}`;
		const create = await client.send(
			new CreateGameCommand({
				format: 'STANDARD',
				gameName,
				playerName: 'Alice',
				decklist: SIMPLE_DECK,
			}),
		);

		const list = await client.send(new ListGamesCommand({ search: gameName }));
		const found = list.games!.find((g) => g.gameId === create.gameId);
		expect(found).toBeDefined();
		expect(found!.status).toBe('WAITING_FOR_PLAYERS');
		expect(found!.playerCount).toBe(1);
	});

	it('filters by status', async () => {
		await client.send(
			new CreateGameCommand({
				format: 'STANDARD',
				gameName: 'Test Game',
				playerName: 'Alice',
				decklist: SIMPLE_DECK,
			}),
		);

		const waiting = await client.send(new ListGamesCommand({ status: 'WAITING_FOR_PLAYERS' }));
		expect(waiting.games!.length).toBeGreaterThanOrEqual(1);
		for (const game of waiting.games!) {
			expect(game.status).toBe('WAITING_FOR_PLAYERS');
		}
	});
});

describe('Game formats', () => {
	it('stores the format and checks a joining deck against it', async () => {
		const create = await client.send(
			new CreateGameCommand({
				format: 'MODERN',
				gameName: 'Modern Game',
				playerName: 'Alice',
				decklist: BOROS_ENERGY.decklist,
				sideboard: BOROS_ENERGY.sideboard,
			}),
		);

		const list = await client.send(new ListGamesCommand({}));
		const found = list.games!.find((game) => game.gameId === create.gameId);
		expect(found!.format).toBe('MODERN');

		const state = await client.send(new GetGameStateCommand({ gameId: create.gameId! }));
		expect(state.format).toBe('MODERN');

		await expect(
			client.send(
				new JoinGameCommand({
					gameId: create.gameId!,
					playerName: 'Bob',
					decklist: BANNED_MODERN_DECK,
				}),
			),
		).rejects.toMatchObject({
			name: 'ValidationException',
			message: 'Simian Spirit Guide is banned in Modern',
		});

		const join = await client.send(
			new JoinGameCommand({
				gameId: create.gameId!,
				playerName: 'Bob',
				decklist: BOROS_ENERGY.decklist,
				sideboard: BOROS_ENERGY.sideboard,
			}),
		);
		expect(join.playerId).toBeDefined();
	});
});

describe('LeaveGame', () => {
	it('player can leave a lobby', async () => {
		const create = await client.send(
			new CreateGameCommand({
				format: 'STANDARD',
				gameName: 'Test Game',
				playerName: 'Alice',
				decklist: SIMPLE_DECK,
			}),
		);
		const join = await client.send(
			new JoinGameCommand({ gameId: create.gameId!, playerName: 'Bob', decklist: SIMPLE_DECK }),
		);

		const result = await client.send(
			new LeaveGameCommand({
				gameId: create.gameId!,
				playerId: join.playerId!,
				playerToken: join.playerToken!,
			}),
		);
		expect(result.playersRemaining).toBe(1);

		const state = await client.send(new GetGameStateCommand({ gameId: create.gameId! }));
		expect(state.players).toHaveLength(1);
		expect(state.players![0].name).toBe('Alice');
	});

	it('game is deleted when last player leaves', async () => {
		const create = await client.send(
			new CreateGameCommand({
				format: 'STANDARD',
				gameName: 'Test Game',
				playerName: 'Alice',
				decklist: SIMPLE_DECK,
			}),
		);

		const result = await client.send(
			new LeaveGameCommand({
				gameId: create.gameId!,
				playerId: create.playerId!,
				playerToken: create.playerToken!,
			}),
		);
		expect(result.playersRemaining).toBe(0);

		await expect(
			client.send(new GetGameStateCommand({ gameId: create.gameId! })),
		).rejects.toThrow();
	});

	it('cannot leave a game that has started', async () => {
		const create = await client.send(
			new CreateGameCommand({
				format: 'STANDARD',
				gameName: 'Test Game',
				playerName: 'Alice',
				decklist: SIMPLE_DECK,
			}),
		);
		const join = await client.send(
			new JoinGameCommand({ gameId: create.gameId!, playerName: 'Bob', decklist: SIMPLE_DECK }),
		);

		await client.send(
			new SetReadyCommand({
				gameId: create.gameId!,
				playerId: create.playerId!,
				playerToken: create.playerToken!,
				ready: true,
			}),
		);
		await client.send(
			new SetReadyCommand({
				gameId: create.gameId!,
				playerId: join.playerId!,
				playerToken: join.playerToken!,
				ready: true,
			}),
		);

		await expect(
			client.send(
				new LeaveGameCommand({
					gameId: create.gameId!,
					playerId: create.playerId!,
					playerToken: create.playerToken!,
				}),
			),
		).rejects.toMatchObject({ name: 'IllegalActionError' });
	});
});

describe('Lobby API key enforcement', () => {
	const noKeyClient = createClient({ withApiKey: false });

	(isLocal ? it.skip : it)('ListGames requires API key', async () => {
		await expect(noKeyClient.send(new ListGamesCommand({}))).rejects.toThrow();
	});

	(isLocal ? it.skip : it)('LeaveGame requires API key', async () => {
		await expect(
			noKeyClient.send(
				new LeaveGameCommand({ gameId: 'fake', playerId: 'fake', playerToken: 'fake' }),
			),
		).rejects.toThrow();
	});

	(isLocal ? it.skip : it)('JoinGame requires API key', async () => {
		await expect(
			noKeyClient.send(
				new JoinGameCommand({ gameId: 'fake', playerName: 'test', decklist: SIMPLE_DECK }),
			),
		).rejects.toThrow();
	});
});
