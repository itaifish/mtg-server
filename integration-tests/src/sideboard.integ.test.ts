import { CreateGameCommand, JoinGameCommand } from '@mtg-server/client';

import { BOROS_ENERGY, ELDRAZI_TRON, cardCount } from './decks';
import { cleanupGame, registerPlayerToken } from './game-helpers';
import { createClient } from './test-helpers';

const client = createClient();

/** CR 100.4a: a Constructed sideboard has at most 15 cards. */
const MAX_SIDEBOARD_CARDS = 15;
const EXTRA_CARD = { cardName: 'Torpor Orb', count: 1 };

describe('Sideboards', () => {
	const created: { gameId: string; playerIds: string[] }[] = [];

	afterAll(async () => {
		for (const { gameId, playerIds } of created) await cleanupGame(gameId, playerIds);
	});

	it('creates and joins a game with 15-card sideboards', async () => {
		expect(cardCount(ELDRAZI_TRON.sideboard)).toBe(MAX_SIDEBOARD_CARDS);
		expect(cardCount(BOROS_ENERGY.sideboard)).toBe(MAX_SIDEBOARD_CARDS);

		const create = await client.send(
			new CreateGameCommand({
				format: 'STANDARD',
				gameName: 'Sideboard Game',
				playerName: 'Alice',
				decklist: ELDRAZI_TRON.decklist,
				sideboard: ELDRAZI_TRON.sideboard,
			}),
		);
		expect(create.gameId).toBeDefined();
		registerPlayerToken(create.playerId!, create.playerToken!);

		const join = await client.send(
			new JoinGameCommand({
				gameId: create.gameId!,
				playerName: 'Bob',
				decklist: BOROS_ENERGY.decklist,
				sideboard: BOROS_ENERGY.sideboard,
			}),
		);
		expect(join.playerId).toBeDefined();
		registerPlayerToken(join.playerId!, join.playerToken!);
		created.push({ gameId: create.gameId!, playerIds: [create.playerId!, join.playerId!] });
	});

	it('refuses a sideboard over 15 cards', async () => {
		await expect(
			client.send(
				new CreateGameCommand({
					format: 'STANDARD',
					gameName: 'Sideboard Game',
					playerName: 'Alice',
					decklist: ELDRAZI_TRON.decklist,
					sideboard: [...ELDRAZI_TRON.sideboard, EXTRA_CARD],
				}),
			),
		).rejects.toThrow();
	});
});
