import { MatchScore } from './MatchScore';
import { useMatch } from './useMatch';

/** The match score on the spectator page. Renders nothing for a game that is not part of a match. */
export function SpectatorMatchScore({ gameId }: { gameId: string }) {
  const { match } = useMatch(gameId);
  return match ? <MatchScore match={match} /> : null;
}
