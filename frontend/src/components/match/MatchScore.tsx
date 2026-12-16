import { MatchLength, MatchStatus } from '@/types/enums';
import type { MatchView } from '@/types/api';

const LENGTH_LABEL = {
  [MatchLength.BEST_OF_ONE]: 'Best of one',
  [MatchLength.BEST_OF_THREE]: 'Best of three',
} as const satisfies Record<MatchLength, string>;

export const MATCH_DRAWN_LABEL = 'Match drawn';

function resultLabel(match: MatchView): string | null {
  if (match.status !== MatchStatus.FINISHED) return null;
  const winner = match.players.find((player) => player.playerId === match.winnerId);
  return winner ? `${winner.name} wins the match` : MATCH_DRAWN_LABEL;
}

/** The match score, for players and spectators. */
export function MatchScore({ match }: { match: MatchView }) {
  const score = match.players.map((player) => `${player.name} ${player.wins}`).join(' - ');
  const result = resultLabel(match);
  return (
    <div role="status" aria-label="Match score" style={{ display: 'flex', gap: '12px', alignItems: 'center', flexWrap: 'wrap', fontSize: '0.9rem' }}>
      <span>{LENGTH_LABEL[match.length]}</span>
      <strong>{score}</strong>
      <span>{`Game ${match.games.length}`}</span>
      {result && <strong>{result}</strong>}
    </div>
  );
}
