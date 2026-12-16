import { gameEnding } from './game-ending';

const ALIVE = { hasLost: false };
const LOST = { hasLost: true };

describe('gameEnding', () => {
	it('is won when one player lost', () => {
		expect(gameEnding([ALIVE, LOST])).toBe('won');
		expect(gameEnding([LOST, ALIVE])).toBe('won');
	});

	// CR 104.4a: both players at 0 life, or both with an empty library to
	// draw from, lose in the same check of state-based actions.
	it('is drawn when every player lost at once', () => {
		expect(gameEnding([LOST, LOST])).toBe('drawn');
	});

	it('is no ending when nobody lost', () => {
		expect(gameEnding([ALIVE, ALIVE])).toBeUndefined();
	});

	it('is no ending without players', () => {
		expect(gameEnding([])).toBeUndefined();
	});
});
