import type { MatchView } from '@/types/api';

/** Who won the game that just ended, in the words of the player reading it. Null before any game ended. */
export function lastGameResult(match: MatchView, playerId: string): string | null {
  const last = [...match.games].reverse().find((game) => game.finished);
  if (!last) return null;
  const score = match.players.map((player) => `${player.name} ${player.wins}`).join(' - ');
  if (!last.winnerId) return `Game ${last.gameNumber} was a draw. The match stands at ${score}.`;
  const winner = match.players.find((player) => player.playerId === last.winnerId);
  const outcome = last.winnerId === playerId
    ? `You won game ${last.gameNumber}.`
    : `${winner?.name ?? 'Your opponent'} won game ${last.gameNumber}.`;
  return `${outcome} The match stands at ${score}.`;
}

/**
 * What the server still waits for before it starts the next game: both decks
 * and the play or draw choice. Empty when everything is in.
 */
export function nextGameBlockers(match: MatchView, playerId: string): string[] {
  const blockers: string[] = [];
  for (const player of match.players) {
    if (player.deckSubmitted) continue;
    blockers.push(player.playerId === playerId ? 'you submit your deck' : `${player.name} submits a deck`);
  }
  if (!match.playOrDraw && match.playOrderChooser) {
    const chooser = match.players.find((player) => player.playerId === match.playOrderChooser);
    blockers.push(match.playOrderChooser === playerId
      ? 'you choose play or draw'
      : `${chooser?.name ?? 'your opponent'} chooses play or draw`);
  }
  return blockers;
}
