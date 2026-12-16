import { playerTokenFor, rememberPlayerToken } from '@/api/playerTokens';
import type { MatchView } from '@/types/api';

/**
 * Every game of a match uses the same player tokens. Finds the player this
 * client holds a token for in any game of the match, and saves that token for
 * the current game so the client can play it. Returns the player, or null for
 * a spectator.
 */
export function adoptMatchSeat(match: MatchView): string | null {
  for (const game of match.games) {
    for (const player of match.players) {
      const token = playerTokenFor(game.gameId, player.playerId);
      if (!token) continue;
      if (!playerTokenFor(match.currentGameId, player.playerId)) {
        rememberPlayerToken(match.currentGameId, player.playerId, token);
      }
      return player.playerId;
    }
  }
  return null;
}
