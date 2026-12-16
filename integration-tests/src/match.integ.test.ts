import {
	ChoosePlayOrDrawCommand,
	ConcedeMatchCommand,
	CreateGameCommand,
	GetGameStateCommand,
	GetMatchCommand,
	JoinGameCommand,
	SetReadyCommand,
	SubmitMatchDeckCommand,
} from '@mtg-server/client';
import type { DecklistEntry, MatchView } from '@mtg-server/client';

import { BOROS_ENERGY, ELDRAZI_TRON } from './decks';
import type { Deck } from './decks';
import { playerTokenOf, registerPlayerToken, submitAction } from './game-helpers';
import { createClient } from './test-helpers';

const client = createClient();

const MATCH_NAME = 'Match Game';
const SIDEBOARDING = 'SIDEBOARDING';
const IN_GAME = 'IN_GAME';
const FINISHED = 'FINISHED';
const MULLIGAN = 'MULLIGAN';

interface MatchSetup {
	gameId: string;
	matchId: string;
	aliceId: string;
	bobId: string;
}

async function createMatch(aliceDeck: Deck, bobDeck: Deck): Promise<MatchSetup> {
	const create = await client.send(
		new CreateGameCommand({
			format: 'MODERN',
			gameName: MATCH_NAME,
			playerName: 'Alice',
			decklist: aliceDeck.decklist,
			sideboard: aliceDeck.sideboard,
			matchLength: 'BEST_OF_THREE',
		}),
	);
	registerPlayerToken(create.playerId!, create.playerToken!);
	const join = await client.send(
		new JoinGameCommand({
			gameId: create.gameId!,
			playerName: 'Bob',
			decklist: bobDeck.decklist,
			sideboard: bobDeck.sideboard,
		}),
	);
	registerPlayerToken(join.playerId!, join.playerToken!);
	expect(join.matchId).toBe(create.matchId);
	for (const playerId of [create.playerId!, join.playerId!]) {
		await client.send(
			new SetReadyCommand({
				gameId: create.gameId!,
				playerId,
				playerToken: playerTokenOf(playerId),
				ready: true,
			}),
		);
	}
	return {
		gameId: create.gameId!,
		matchId: create.matchId!,
		aliceId: create.playerId!,
		bobId: join.playerId!,
	};
}

async function getMatch(gameId: string, playerId?: string): Promise<MatchView> {
	const res = await client.send(
		new GetMatchCommand({
			gameId,
			playerToken: playerId ? playerTokenOf(playerId) : undefined,
		}),
	);
	return res.match!;
}

async function submitDeck(
	setup: MatchSetup,
	playerId: string,
	decklist: DecklistEntry[],
	sideboard: DecklistEntry[],
): Promise<MatchView> {
	const res = await client.send(
		new SubmitMatchDeckCommand({
			matchId: setup.matchId,
			playerId,
			playerToken: playerTokenOf(playerId),
			decklist,
			sideboard,
		}),
	);
	return res.match!;
}

/** Moves every copy of `cardName` from the main deck into the sideboard and the reverse for `incoming`. */
function swap(
	deck: Deck,
	outgoing: string,
	incoming: string,
): { decklist: DecklistEntry[]; sideboard: DecklistEntry[] } {
	const out = deck.decklist.find((entry) => entry.cardName === outgoing)!;
	const into = deck.sideboard.find((entry) => entry.cardName === incoming)!;
	const count = Math.min(out.count!, into.count!);
	const adjust = (list: DecklistEntry[], name: string, change: number) =>
		list
			.map((entry) =>
				entry.cardName === name ? { ...entry, count: entry.count! + change } : entry,
			)
			.filter((entry) => entry.count! > 0);
	const addTo = (list: DecklistEntry[], name: string) =>
		list.some((entry) => entry.cardName === name)
			? adjust(list, name, count)
			: [...list, { cardName: name, count }];
	return {
		decklist: addTo(adjust(deck.decklist, outgoing, -count), incoming),
		sideboard: addTo(adjust(deck.sideboard, incoming, -count), outgoing),
	};
}

describe('Best-of-three matches', () => {
	it('sideboards between games, lets the loser draw, and ends on a match concession', async () => {
		const setup = await createMatch(BOROS_ENERGY, ELDRAZI_TRON);
		await submitAction(setup.gameId, setup.aliceId, { concede: {} });

		const spectator = await getMatch(setup.gameId);
		expect(spectator.status).toBe(SIDEBOARDING);
		expect(spectator.yourDeck).toBeUndefined();
		expect(spectator.playOrderChooser).toBe(setup.aliceId);
		expect(spectator.players!.find((p) => p.playerId === setup.bobId)!.wins).toBe(1);

		await expect(
			client.send(
				new ChoosePlayOrDrawCommand({
					matchId: setup.matchId,
					playerId: setup.bobId,
					playerToken: playerTokenOf(setup.bobId),
					choice: 'PLAY',
				}),
			),
		).rejects.toThrow(/loser of the last game/);

		await expect(
			submitDeck(setup, setup.aliceId, BOROS_ENERGY.decklist.slice(1), BOROS_ENERGY.sideboard),
		).rejects.toThrow(/registered/);

		const aliceDeck = swap(
			BOROS_ENERGY,
			BOROS_ENERGY.decklist[0].cardName!,
			BOROS_ENERGY.sideboard[0].cardName!,
		);
		await submitDeck(setup, setup.aliceId, aliceDeck.decklist, aliceDeck.sideboard);
		await client.send(
			new ChoosePlayOrDrawCommand({
				matchId: setup.matchId,
				playerId: setup.aliceId,
				playerToken: playerTokenOf(setup.aliceId),
				choice: 'DRAW',
			}),
		);
		const started = await submitDeck(
			setup,
			setup.bobId,
			ELDRAZI_TRON.decklist,
			ELDRAZI_TRON.sideboard,
		);

		expect(started.status).toBe(IN_GAME);
		expect(started.games).toHaveLength(2);
		const secondGame = started.currentGameId!;
		expect(secondGame).not.toBe(setup.gameId);
		const state = await client.send(
			new GetGameStateCommand({ gameId: secondGame, playerToken: playerTokenOf(setup.aliceId) }),
		);
		expect(state.status).toBe(MULLIGAN);
		expect(state.hand).toHaveLength(7);

		const conceded = await client.send(
			new ConcedeMatchCommand({
				matchId: setup.matchId,
				playerId: setup.bobId,
				playerToken: playerTokenOf(setup.bobId),
			}),
		);
		expect(conceded.match!.status).toBe(FINISHED);
		expect(conceded.match!.winnerId).toBe(setup.aliceId);
		const after = await client.send(new GetGameStateCommand({ gameId: secondGame }));
		expect(after.status).toBe(FINISHED);
	});

	it('reports a game that is not part of a match as not found', async () => {
		const create = await client.send(
			new CreateGameCommand({
				format: 'MODERN',
				gameName: MATCH_NAME,
				playerName: 'Alice',
				decklist: BOROS_ENERGY.decklist,
				sideboard: BOROS_ENERGY.sideboard,
			}),
		);
		registerPlayerToken(create.playerId!, create.playerToken!);

		await expect(client.send(new GetMatchCommand({ gameId: create.gameId! }))).rejects.toThrow(
			/not part of a match/,
		);
	});
});
