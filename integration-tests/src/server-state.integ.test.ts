import { CreateGameCommand, JoinGameCommand, SetReadyCommand } from '@mtg-server/client';
import type { DecklistEntry } from '@mtg-server/client';

import {
	cleanupGame,
	getState,
	playerTokenOf,
	registerGamePlayers,
	registerPlayerToken,
	submitAction,
} from './game-helpers';
import { API_KEY, API_URL, createClient } from './test-helpers';

const client = createClient();

const LAND_DECK: DecklistEntry[] = [{ cardName: 'Island', count: 40 }];
const MAX_PLAYERS_PER_GAME = 2;
const CONCURRENT_JOINS = 8;
const CONCURRENT_ROUNDS = 5;
const MAX_GAME_NAME_LENGTH = 64;
const MAX_DECKLIST_ENTRIES = 250;
const MAX_SIDEBOARD_ENTRIES = 15;
/** Larger than the server's 64 KiB limit on a request body. */
const OVERSIZED_BODY_BYTES = 128 * 1024;
const PAYLOAD_TOO_LARGE = 413;
const GAME_FULL = { name: 'GameFullError' };
const VALIDATION = { name: 'ValidationException' };

interface Lobby {
	gameId: string;
	aliceId: string;
	bobId: string;
}

async function createLobby(): Promise<{ gameId: string; aliceId: string }> {
	const create = await client.send(
		new CreateGameCommand({
			format: 'STANDARD',
			gameName: 'Server State',
			playerName: 'Alice',
			decklist: LAND_DECK,
		}),
	);
	registerPlayerToken(create.playerId!, create.playerToken!);
	return { gameId: create.gameId!, aliceId: create.playerId! };
}

async function join(gameId: string, playerName: string): Promise<string> {
	const joined = await client.send(
		new JoinGameCommand({ gameId, playerName, decklist: LAND_DECK }),
	);
	registerPlayerToken(joined.playerId!, joined.playerToken!);
	return joined.playerId!;
}

async function createFullLobby(): Promise<Lobby> {
	const { gameId, aliceId } = await createLobby();
	const bobId = await join(gameId, 'Bob');
	registerGamePlayers(gameId, [aliceId, bobId]);
	return { gameId, aliceId, bobId };
}

function setReady(gameId: string, playerId: string) {
	return client.send(
		new SetReadyCommand({ gameId, playerId, playerToken: playerTokenOf(playerId), ready: true }),
	);
}

function createGameWith(overrides: Partial<ConstructorParameters<typeof CreateGameCommand>[0]>) {
	return client.send(
		new CreateGameCommand({
			format: 'STANDARD',
			gameName: 'Validation',
			playerName: 'Alice',
			decklist: LAND_DECK,
			...overrides,
		}),
	);
}

/**
 * Runs a race in several games at once. Each game is separate, so running the
 * rounds together tries the race as often as running them one by one.
 */
async function inRounds(round: () => Promise<void>): Promise<void> {
	await Promise.all(Array.from({ length: CONCURRENT_ROUNDS }, round));
}

function distinctEntries(count: number): DecklistEntry[] {
	return Array.from({ length: count }, (_, i) => ({ cardName: `Card ${i}`, count: 1 }));
}

describe('Concurrent requests', () => {
	const lobbies: Lobby[] = [];

	afterAll(async () => {
		for (const { gameId, aliceId, bobId } of lobbies) await cleanupGame(gameId, [aliceId, bobId]);
	});

	it('concurrent joins seat exactly one more player', async () => {
		const { gameId, aliceId } = await createLobby();

		const results = await Promise.allSettled(
			Array.from({ length: CONCURRENT_JOINS }, (_, i) => join(gameId, `Player ${i}`)),
		);

		const seated = results.filter((result) => result.status === 'fulfilled');
		const refused = results.filter((result) => result.status === 'rejected');
		expect(seated).toHaveLength(MAX_PLAYERS_PER_GAME - 1);
		for (const result of refused) {
			expect((result as PromiseRejectedResult).reason).toMatchObject(GAME_FULL);
		}
		const bobId = (seated[0] as PromiseFulfilledResult<string>).value;
		lobbies.push({ gameId, aliceId, bobId });

		const state = await getState(gameId);
		expect(state.players!.map((p) => p.playerId).sort()).toEqual([aliceId, bobId].sort());
	});

	it('both players readying at once both count', async () => {
		await inRounds(async () => {
			const lobby = await createFullLobby();
			lobbies.push(lobby);

			const answers = await Promise.all([
				setReady(lobby.gameId, lobby.aliceId),
				setReady(lobby.gameId, lobby.bobId),
			]);

			expect(answers.filter((answer) => answer.allReady)).toHaveLength(1);
			const state = await getState(lobby.gameId);
			expect(state.status).toBe('CHOOSING_PLAY_ORDER');
			expect(state.players!.every((p) => p.ready)).toBe(true);
		});
	});

	it('both players keeping at once both count', async () => {
		await inRounds(async () => {
			const lobby = await createFullLobby();
			lobbies.push(lobby);
			await setReady(lobby.gameId, lobby.aliceId);
			await setReady(lobby.gameId, lobby.bobId);
			const chooserId = (await getState(lobby.gameId)).playOrderChooserId!;
			await submitAction(lobby.gameId, chooserId, {
				chooseFirstPlayer: { firstPlayerId: lobby.aliceId },
			});
			const before = (await getState(lobby.gameId)).actionCount!;

			await Promise.all([
				submitAction(lobby.gameId, lobby.aliceId, { keepHand: {} }),
				submitAction(lobby.gameId, lobby.bobId, { keepHand: {} }),
			]);

			const state = await getState(lobby.gameId);
			expect(state.status).toBe('IN_PROGRESS');
			expect(state.players!.every((p) => p.hasKept)).toBe(true);
			expect(state.actionCount!).toBeGreaterThanOrEqual(before + MAX_PLAYERS_PER_GAME);
		});
	});
});

describe('Lobby limits', () => {
	it('a full game refuses another player', async () => {
		const lobby = await createFullLobby();
		try {
			await expect(join(lobby.gameId, 'Carol')).rejects.toMatchObject(GAME_FULL);
			expect((await getState(lobby.gameId)).players).toHaveLength(MAX_PLAYERS_PER_GAME);
		} finally {
			await cleanupGame(lobby.gameId, [lobby.aliceId, lobby.bobId]);
		}
	});

	it('refuses an empty player name', async () => {
		await expect(createGameWith({ playerName: '' })).rejects.toMatchObject(VALIDATION);
	});

	it('refuses a game name over the length limit', async () => {
		await expect(
			createGameWith({ gameName: 'x'.repeat(MAX_GAME_NAME_LENGTH + 1) }),
		).rejects.toMatchObject(VALIDATION);
	});

	it('refuses a decklist entry with no cards', async () => {
		await expect(
			createGameWith({ decklist: [...LAND_DECK, { cardName: 'Mountain', count: 0 }] }),
		).rejects.toMatchObject(VALIDATION);
	});

	it('refuses a decklist with too many entries', async () => {
		await expect(
			createGameWith({ decklist: distinctEntries(MAX_DECKLIST_ENTRIES + 1) }),
		).rejects.toMatchObject(VALIDATION);
	});

	it('refuses a sideboard with too many entries', async () => {
		await expect(
			createGameWith({ sideboard: distinctEntries(MAX_SIDEBOARD_ENTRIES + 1) }),
		).rejects.toMatchObject(VALIDATION);
	});

	it('refuses a request body over the size limit', async () => {
		const headers: Record<string, string> = { 'content-type': 'application/json' };
		if (API_KEY) headers['x-api-key'] = API_KEY;

		const response = await fetch(`${API_URL}/games`, {
			method: 'POST',
			headers,
			body: JSON.stringify({ padding: 'x'.repeat(OVERSIZED_BODY_BYTES) }),
		});

		expect(response.status).toBe(PAYLOAD_TOO_LARGE);
	});
});
