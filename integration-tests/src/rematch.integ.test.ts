import { randomUUID } from 'node:crypto';

import {
	CreateGameCommand,
	JoinGameCommand,
	ListGamesCommand,
	OfferRematchCommand,
} from '@mtg-server/client';

import {
	cleanupGame,
	playerTokenOf,
	registerPlayerToken,
	setupGame,
	submitAction,
} from './game-helpers';
import { createClient } from './test-helpers';

const client = createClient();

const GREEN_DECK = [
	{ cardName: 'Forest', count: 17 },
	{ cardName: 'Grizzly Bears', count: 13 },
];
const UNAUTHORIZED = { name: 'UnauthorizedError' };
const WAITING = 'WAITING_FOR_PLAYERS';

interface Lobby {
	gameId: string;
	playerId: string;
	name: string;
}

/** A lobby with a name no other game has, so a search finds only it. */
async function openLobby(playerName: string): Promise<Lobby> {
	const name = `Rematch ${randomUUID()}`;
	const create = await client.send(
		new CreateGameCommand({
			format: 'STANDARD',
			gameName: name,
			playerName,
			decklist: GREEN_DECK,
		}),
	);
	registerPlayerToken(create.playerId!, create.playerToken!);
	return { gameId: create.gameId!, playerId: create.playerId!, name };
}

async function isListed(lobby: Lobby): Promise<boolean> {
	const list = await client.send(new ListGamesCommand({ status: WAITING, search: lobby.name }));
	return list.games!.some((game) => game.gameId === lobby.gameId);
}

describe('OfferRematch', () => {
	let finishedGameId: string;
	let aliceId: string;
	let bobId: string;
	let aliceLobby: Lobby;
	let strangerLobby: Lobby;

	/** What the server answers Alice for an offer of `lobby` with `lobbyToken`. */
	function offer(lobby: Lobby, lobbyToken: string | undefined) {
		return client.send(
			new OfferRematchCommand({
				gameId: finishedGameId,
				playerId: aliceId,
				playerToken: playerTokenOf(aliceId),
				rematchGameId: lobby.gameId,
				lobbyToken,
			}),
		);
	}

	async function lobbyBobReads(): Promise<string | undefined> {
		const read = await client.send(
			new OfferRematchCommand({
				gameId: finishedGameId,
				playerId: bobId,
				playerToken: playerTokenOf(bobId),
			}),
		);
		return read.rematchGameId;
	}

	beforeAll(async () => {
		const setup = await setupGame(GREEN_DECK);
		finishedGameId = setup.gameId;
		aliceId = setup.aliceId;
		bobId = setup.bobId;
		const conceded = await submitAction(finishedGameId, bobId, { concede: {} });
		expect(conceded.status).toBe('FINISHED');
		aliceLobby = await openLobby('Alice');
		strangerLobby = await openLobby('Stranger');
	});

	afterAll(async () => {
		for (const lobby of [aliceLobby, strangerLobby]) {
			if (lobby) await cleanupGame(lobby.gameId, [lobby.playerId]);
		}
	});

	it('refuses an offer without the token of a seat in the lobby', async () => {
		await expect(offer(aliceLobby, undefined)).rejects.toMatchObject(UNAUTHORIZED);
		expect(await lobbyBobReads()).toBeUndefined();
	});

	it('refuses an offer of a lobby the player does not sit in', async () => {
		const tokenOfAnotherLobby = playerTokenOf(aliceLobby.playerId);

		await expect(offer(strangerLobby, tokenOfAnotherLobby)).rejects.toMatchObject(UNAUTHORIZED);
		expect(await lobbyBobReads()).toBeUndefined();
	});

	it('records the lobby of the player and takes it off the lobby list', async () => {
		expect(await isListed(aliceLobby)).toBe(true);

		const offered = await offer(aliceLobby, playerTokenOf(aliceLobby.playerId));

		expect(offered.rematchGameId).toBe(aliceLobby.gameId);
		expect(await lobbyBobReads()).toBe(aliceLobby.gameId);
		expect(await isListed(aliceLobby)).toBe(false);
		expect(await isListed(strangerLobby)).toBe(true);
	});

	it('stops offering the lobby once the opponent took its last seat', async () => {
		const join = await client.send(
			new JoinGameCommand({ gameId: aliceLobby.gameId, playerName: 'Bob', decklist: GREEN_DECK }),
		);
		registerPlayerToken(join.playerId!, join.playerToken!);

		expect(await lobbyBobReads()).toBeUndefined();
		expect(await isListed(aliceLobby)).toBe(false);

		await cleanupGame(aliceLobby.gameId, [aliceLobby.playerId, join.playerId!]);
	});
});
