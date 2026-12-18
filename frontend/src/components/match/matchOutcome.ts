import { MatchStatus } from '@/types/enums';
import type { MatchLength } from '@/types/enums';
import type { MatchGame, MatchView } from '@/types/api';

/** CR 100.6a: the game wins that take a match of each length. */
const WINS_TO_TAKE_MATCH = {
  BEST_OF_ONE: 1,
  BEST_OF_THREE: 2,
} as const satisfies Record<MatchLength, number>;

/** The wins of each player, for example "Alice 0 - Bob 1". */
export function matchScoreLine(match: MatchView): string {
  return match.players.map((player) => `${player.name} ${player.wins}`).join(' - ');
}

/** The server records a game's result in the match when the match is next read, so the match can lag the game for a moment. */
function recordedResultOf(match: MatchView, gameId: string): MatchGame | undefined {
  return match.games.find((game) => game.gameId === gameId && game.finished);
}

/**
 * What the result screen of the game `gameId` says about its match: the final
 * result, or the score and that sideboarding for the next game follows. Null
 * until the match has recorded the result of that game.
 */
export function matchOutcomeLine(match: MatchView, gameId: string): string | null {
  const finishedGame = recordedResultOf(match, gameId);
  if (!finishedGame) return null;
  if (match.status === MatchStatus.FINISHED) {
    const winner = match.players.find((player) => player.playerId === match.winnerId);
    if (!winner) return `The match is a draw: ${matchScoreLine(match)}.`;
    return winner.wins < WINS_TO_TAKE_MATCH[match.length]
      ? `${winner.name} wins the match, which ended early at ${matchScoreLine(match)}.`
      : `${winner.name} wins the match: ${matchScoreLine(match)}.`;
  }
  return `The match goes on at ${matchScoreLine(match)}. Sideboarding for game ${finishedGame.gameNumber + 1} comes next.`;
}

/** A game outside any match can be played again at once. A game of a match only once the whole match is over. */
export function matchAllowsRematch(match: MatchView | null | undefined): boolean {
  return !match || match.status === MatchStatus.FINISHED;
}
