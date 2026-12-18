import type { GetGameStateCommandOutput, PlayerInfo } from '@mtg-server/client';

import {
	AMULET_TITAN,
	AZORIUS_CONTROL,
	BOROS_ENERGY,
	ALLOSAURUS_COMBO,
	BOROS_PONZA,
	BURN,
	cardCount,
	CHORD_TOOLBOX,
	DIMIR_CONTROL,
	DOMAIN_ZOO,
	ELDRAZI_TRON,
	ELDRAZI_AGGRO,
	ESPER_GORYOS,
	ESPER_CONTROL,
	ESPER_BLINK,
	GRIXIS_REANIMATOR,
	GRUUL_VALAKUT,
	INSTANT_REANIMATOR,
	IZZET_PROWESS,
	LANDLESS_BELCHER,
	LIVING_END,
	PINNACLE_AFFINITY,
	RAKDOS_DELIRIUM,
	RUBY_STORM,
	type Deck,
} from './decks';
import { gameEnding } from './game-ending';
import { cleanupGame, setupMatch, type GameSetup } from './game-helpers';
import { turnMarker } from './game-log';
import { greedyGameTimeout, playGreedyGame, type GreedyOutcome } from './greedy-player';

const TURN_CAP = 40;
const MAIN_DECK_SIZE = 60;
const SIDEBOARD_SIZE = 15;
/** CR 104.3d */
const LETHAL_POISON = 10;
const FIRST_TURN = 1;

interface NamedDeck {
	name: string;
	deck: Deck;
}

const DECKS: NamedDeck[] = [
	{ name: 'Boros Energy', deck: BOROS_ENERGY },
	{ name: 'Eldrazi Tron', deck: ELDRAZI_TRON },
	{ name: 'Pinnacle Affinity', deck: PINNACLE_AFFINITY },
	{ name: 'Rakdos Delirium', deck: RAKDOS_DELIRIUM },
	{ name: 'Azorius Control', deck: AZORIUS_CONTROL },
	{ name: 'Izzet Prowess', deck: IZZET_PROWESS },
	{ name: 'Esper Blink', deck: ESPER_BLINK },
	{ name: 'Dimir Control', deck: DIMIR_CONTROL },
	{ name: 'Ruby Storm', deck: RUBY_STORM },
	{ name: 'Amulet Titan', deck: AMULET_TITAN },
	{ name: 'Living End', deck: LIVING_END },
	{ name: 'Instant Reanimator', deck: INSTANT_REANIMATOR },
	{ name: 'Domain Zoo', deck: DOMAIN_ZOO },
	{ name: 'Chord Toolbox', deck: CHORD_TOOLBOX },
	{ name: 'Esper Control', deck: ESPER_CONTROL },
	{ name: 'Boros Ponza', deck: BOROS_PONZA },
	{ name: 'Allosaurus Combo', deck: ALLOSAURUS_COMBO },
	{ name: 'Landless Belcher', deck: LANDLESS_BELCHER },
	{ name: 'Gruul Valakut', deck: GRUUL_VALAKUT },
	{ name: 'Burn', deck: BURN },
	{ name: 'Grixis Reanimator', deck: GRIXIS_REANIMATOR },
	{ name: 'Eldrazi Aggro', deck: ELDRAZI_AGGRO },
	{ name: "Esper Goryo's", deck: ESPER_GORYOS },
];

interface Pairing {
	title: string;
	first: Deck;
	second: Deck;
}

/**
 * Each deck plays the next deck in the list and the last deck plays the
 * first, so every deck takes the first turn in one game and the second turn
 * in another.
 */
const PAIRINGS: Pairing[] = DECKS.map((first, index) => {
	const second = DECKS[(index + 1) % DECKS.length];
	return { title: `${first.name} versus ${second.name}`, first: first.deck, second: second.deck };
});

interface PlayedGame {
	setup: GameSetup;
	outcome: GreedyOutcome;
	millis: number;
}

function playerOf(state: GetGameStateCommandOutput, playerId: string): PlayerInfo {
	return (state.players ?? []).find((player) => player.playerId === playerId)!;
}

/** The reason the server logs when a card says its controller loses the game. */
const LOST_TO_EFFECT = "lost the game: a card's effect";

/**
 * CR 104.3b, 104.3c, 104.3d: the ways a player loses without conceding.
 * CR 104.3e: a card such as Summoner's Pact can also make its controller
 * lose, and the log says so.
 */
function hasReasonToLose(player: PlayerInfo, texts: readonly string[]): boolean {
	return (
		player.lifeTotal! <= 0 ||
		player.librarySize === 0 ||
		player.poisonCounters! >= LETHAL_POISON ||
		texts.includes(`${player.name} ${LOST_TO_EFFECT}`)
	);
}

function describeGame({ title }: Pairing, { outcome, millis }: PlayedGame): string {
	const { finalState } = outcome;
	const lives = (finalState.players ?? [])
		.map((player) => `${player.name} ${player.lifeTotal}`)
		.join(', ');
	return (
		`${title}: ${finalState.status} on turn ${finalState.turnNumber} (${lives}), ` +
		`${outcome.spellsCast} spells, ${outcome.attacks} attacks, ${outcome.log.length} log entries ` +
		`(${outcome.missedLogEntries} missed), ${outcome.requests} requests, ${millis} ms`
	);
}

describe('Frozen decks over HTTP', () => {
	const started: GameSetup[] = [];
	let games: PromiseSettledResult<PlayedGame>[] = [];

	async function play({ first, second }: Pairing): Promise<PlayedGame> {
		const begun = Date.now();
		const setup = await setupMatch(first, second);
		started.push(setup);
		const outcome = await playGreedyGame(setup.gameId, [setup.aliceId, setup.bobId], TURN_CAP);
		return { setup, outcome, millis: Date.now() - begun };
	}

	/**
	 * The game of a pairing. Throws what stopped the game when it did not
	 * reach its end, so each test of that pairing fails with the cause.
	 */
	function gameOf(index: number): PlayedGame {
		const game = games[index];
		if (game.status === 'rejected') throw game.reason;
		return game.value;
	}

	// Each pairing is a separate game on the server, so the games run at
	// the same time.
	beforeAll(async () => {
		games = await Promise.allSettled(PAIRINGS.map(play));
		const summary = games.map((game, index) =>
			game.status === 'fulfilled'
				? describeGame(PAIRINGS[index], game.value)
				: `${PAIRINGS[index].title}: ${String(game.reason)}`,
		);
		console.log(summary.join('\n'));
	}, greedyGameTimeout(TURN_CAP));

	afterAll(async () => {
		await Promise.all(
			started.map(({ gameId, aliceId, bobId }) => cleanupGame(gameId, [aliceId, bobId])),
		);
	});

	it.each(DECKS)('$name brings 60 cards and a 15-card sideboard', ({ deck }) => {
		expect(cardCount(deck.decklist)).toBe(MAIN_DECK_SIZE);
		expect(cardCount(deck.sideboard)).toBe(SIDEBOARD_SIZE);
	});

	// The driver attacks only with the creatures that the server lists, so
	// with an empty list every game would reach the turn cap without combat.
	it('attacks with the creatures that the server lists', () => {
		const attacks = PAIRINGS.map((_, index) => gameOf(index).outcome.attacks);

		expect(attacks.some((count) => count > 0)).toBe(true);
	});

	describe.each(PAIRINGS.map((pairing, index) => ({ ...pairing, index })))(
		'$title',
		({ index }) => {
			it('plays to a winner or the turn cap without a refused action', () => {
				const { finalState, spellsCast, log } = gameOf(index).outcome;
				const texts = log.map((entry) => entry.text!);
				const players = finalState.players ?? [];
				const losers = players.filter((player) => player.hasLost);

				if (finalState.status === 'FINISHED') {
					// CR 104.4a: both players can lose at once, and the game is a draw.
					expect(gameEnding(players)).toBeDefined();
				} else {
					expect(finalState.status).toBe('IN_PROGRESS');
					expect(finalState.turnNumber).toBe(TURN_CAP + 1);
					expect(losers).toHaveLength(0);
				}
				expect(players).toHaveLength(2);
				expect(losers.filter((player) => !hasReasonToLose(player, texts))).toEqual([]);
				expect(players.filter((player) => !player.hasLost && player.lifeTotal! <= 0)).toEqual([]);
				expect(spellsCast).toBeGreaterThan(0);
			});

			it('logs every turn, the lands, the spells and the losing blow', () => {
				const { setup, outcome } = gameOf(index);
				const { finalState, log } = outcome;
				const texts = log.map((entry) => entry.text!);
				const markers = log.map(turnMarker).filter((marker) => marker !== undefined);
				const turns = [...new Set(markers.map((marker) => marker.turn))];
				const firstTurn = markers.find((marker) => marker.turn === FIRST_TURN);

				expect(log[0].sequence).toBe(0);
				expect(finalState.recentEvents!.at(-1)).toEqual(log.at(-1));
				expect(turns).toEqual(
					Array.from({ length: finalState.turnNumber! }, (_, turn) => turn + FIRST_TURN),
				);
				expect(firstTurn?.playerName).toBe(playerOf(finalState, setup.aliceId).name);
				expect(texts.some((text) => text.includes(' played '))).toBe(true);
				expect(texts.some((text) => text.includes(' cast '))).toBe(true);

				const killed = (finalState.players ?? []).filter(
					(player) => player.hasLost && player.lifeTotal! <= 0,
				);
				for (const { name } of killed) {
					const blows = texts.filter(
						(text) => text.endsWith(` damage to ${name}`) || text.startsWith(`${name} lost `),
					);
					expect(blows.length).toBeGreaterThan(0);
				}
			});
		},
	);
});
