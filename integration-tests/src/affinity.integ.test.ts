import { cardCount, ELDRAZI_TRON, PINNACLE_AFFINITY } from './decks';
import { cleanupGame, setupMatch } from './game-helpers';
import { playGreedyGame } from './greedy-player';

const TURN_CAP = 40;
const TEST_TIMEOUT_MS = 600_000;
const MAIN_DECK_SIZE = 60;
const SIDEBOARD_SIZE = 15;

describe('Pinnacle Affinity versus Eldrazi Tron', () => {
	let gameId: string | undefined;
	let players: [string, string] | undefined;

	afterAll(async () => {
		if (gameId && players) await cleanupGame(gameId, players);
	});

	it('brings 60 cards and a 15-card sideboard', () => {
		expect(cardCount(PINNACLE_AFFINITY.decklist)).toBe(MAIN_DECK_SIZE);
		expect(cardCount(PINNACLE_AFFINITY.sideboard)).toBe(SIDEBOARD_SIZE);
	});

	it(
		'plays to a winner or the turn cap without a refused action',
		async () => {
			const setup = await setupMatch(PINNACLE_AFFINITY, ELDRAZI_TRON);
			gameId = setup.gameId;
			players = [setup.aliceId, setup.bobId];

			const { finalState, spellsCast } = await playGreedyGame(gameId, players, TURN_CAP);
			console.log(
				`Affinity vs Tron: ${finalState.status} on turn ${finalState.turnNumber}, ` +
					`${spellsCast} spells.`,
			);

			if (finalState.status === 'FINISHED') {
				const losers = (finalState.players ?? []).filter((player) => player.hasLost);
				expect(losers).toHaveLength(1);
			} else {
				expect(finalState.status).toBe('IN_PROGRESS');
				expect(finalState.turnNumber).toBeGreaterThan(TURN_CAP);
			}
			expect(spellsCast).toBeGreaterThan(0);
		},
		TEST_TIMEOUT_MS,
	);
});
