import type { PlayerInfo } from '@mtg-server/client';

export type GameEnding = 'won' | 'drawn';

/**
 * How a finished game ended, read from who lost. One player is left with
 * every other player a loser (CR 104.2a), or every player lost at once and
 * the game is a draw (CR 104.4a). Undefined when the losers end no game.
 */
export function gameEnding(players: Pick<PlayerInfo, 'hasLost'>[]): GameEnding | undefined {
	if (players.length === 0) return undefined;
	const losers = players.filter((player) => player.hasLost).length;
	if (losers === players.length) return 'drawn';
	return losers === players.length - 1 ? 'won' : undefined;
}
