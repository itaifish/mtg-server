import { useEffect, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { useApiClient } from '@/api/hooks';
import { forgetPlayerToken } from '@/api/playerTokens';
import { MatchStatus } from '@/types/enums';
import type { PlayOrDraw } from '@/types/enums';
import type { MatchDeck, MatchResponse, MatchView } from '@/types/api';
import { Button } from '@/components/shared';
import { MatchScore } from './MatchScore';
import { SideboardingScreen } from './SideboardingScreen';
import { adoptMatchSeat } from './matchSeats';
import { useMatch } from './useMatch';

const CONCEDE_CONFIRMATION = 'Concede the match? You lose the game being played and the match.';

interface MatchPanelProps {
  gameId: string;
  playerId: string;
  /** The game finished or the player lost it. */
  seatOver: boolean;
}

const overlayStyle: React.CSSProperties = {
  position: 'fixed',
  inset: 0,
  zIndex: 1100,
  display: 'flex',
  alignItems: 'center',
  justifyContent: 'center',
  background: 'rgba(0, 0, 0, 0.6)',
  padding: '16px',
};

/**
 * The match around a game for a seated player: the score, a concede-the-match
 * button, the sideboarding screen between games, and the move to the next game.
 * Renders nothing when the game is not part of a match.
 *
 * Every game of a match takes the same player token, so the token is forgotten
 * only when no later game can need it: the game is over and is not part of a
 * match, or the match is over.
 */
export function MatchPanel({ gameId, playerId, seatOver }: MatchPanelProps) {
  const client = useApiClient();
  const navigate = useNavigate();
  const { match, standalone, setMatch } = useMatch(gameId, playerId);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!seatOver) return;
    if (standalone) forgetPlayerToken(gameId, playerId);
    if (match?.status !== MatchStatus.FINISHED) return;
    for (const game of match.games) forgetPlayerToken(game.gameId, playerId);
  }, [seatOver, standalone, match, gameId, playerId]);

  useEffect(() => {
    if (!match || match.status !== MatchStatus.IN_GAME || match.currentGameId === gameId) return;
    if (adoptMatchSeat(match)) navigate(`/game/${encodeURIComponent(match.currentGameId)}`);
  }, [match, gameId, navigate]);

  if (!match) return null;

  const run = async (request: (view: MatchView) => Promise<MatchResponse>) => {
    setBusy(true);
    setError(null);
    try {
      setMatch((await request(match)).match);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const submitDeck = (deck: MatchDeck) =>
    run((view) => client.submitMatchDeck({ matchId: view.matchId, gameId, playerId, deck }));
  const choose = (choice: PlayOrDraw) =>
    run((view) => client.choosePlayOrDraw({ matchId: view.matchId, gameId, playerId, choice }));
  const concede = () => {
    if (!window.confirm(CONCEDE_CONFIRMATION)) return;
    void run((view) => client.concedeMatch({ matchId: view.matchId, gameId, playerId }));
  };

  return (
    <>
      <div style={{ display: 'flex', gap: '12px', alignItems: 'center', padding: '4px 8px' }}>
        <MatchScore match={match} />
        {match.status !== MatchStatus.FINISHED && (
          <Button variant="danger" onClick={concede} disabled={busy} style={{ padding: '2px 10px' }}>
            Concede match
          </Button>
        )}
        {error && match.status !== MatchStatus.SIDEBOARDING && <span role="alert" style={{ color: 'var(--color-danger)' }}>{error}</span>}
      </div>
      {match.status === MatchStatus.SIDEBOARDING && (
        <div style={overlayStyle}>
          <SideboardingScreen
            key={match.games.length}
            match={match}
            playerId={playerId}
            onSubmitDeck={submitDeck}
            onChoose={choose}
            busy={busy}
            error={error}
          />
        </div>
      )}
    </>
  );
}
