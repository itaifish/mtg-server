import { BOROS_ENERGY, ELDRAZI_TRON } from './decks';
import { cleanupGame, setupMatch } from './game-helpers';
import { playGreedyGame } from './greedy-player';

const TURN_CAP = 40;
const TEST_TIMEOUT_MS = 600_000;

describe('Boros Energy versus Eldrazi Tron', () => {
	let gameId: string | undefined;
	let players: [string, string] | undefined;

	afterAll(async () => {
		if (gameId && players) await cleanupGame(gameId, players);
	});

	it(
		'plays to a winner or the turn cap without a refused action',
		async () => {
			const setup = await setupMatch(BOROS_ENERGY, ELDRAZI_TRON);
			gameId = setup.gameId;
			players = [setup.aliceId, setup.bobId];

			const { finalState, spellsCast, attacks } = await playGreedyGame(gameId, players, TURN_CAP);
			const summary = (finalState.players ?? [])
				.map((player) => `${player.name}: ${player.lifeTotal} life`)
				.join(', ');
			console.log(
				`Boros vs Tron: ${finalState.status} on turn ${finalState.turnNumber}, ` +
					`${spellsCast} spells, ${attacks} attacks. ${summary}`,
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
