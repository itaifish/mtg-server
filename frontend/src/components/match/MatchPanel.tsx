import { useEffect, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { useApiClient } from '@/api/hooks';
import { useLobbyStore } from '@/stores/lobbyStore';
import { MatchStatus } from '@/types/enums';
import type { PlayOrDraw } from '@/types/enums';
import type { MatchDeck, MatchResponse, MatchView } from '@/types/api';
import { Button } from '@/components/shared';
import { ConfirmDialog } from '@/components/game/ConfirmDialog';
import { MatchScore } from './MatchScore';
import { SideboardingScreen } from './SideboardingScreen';
import { adoptMatchSeat } from './matchSeats';
import { useMatch } from './useMatch';

export const CONCEDE_MATCH_TITLE = 'Concede match?';
export const CONCEDE_MATCH_MESSAGE = 'You lose the game being played and the whole match. This cannot be undone.';
const CONCEDE_MATCH_LABEL = 'Concede match';

interface MatchPanelProps {
  gameId: string;
  playerId: string;
  /** The game finished or the player lost it. The token stays for a rematch. */
  seatOver: boolean;
  /** Receives the match each time it is read. Null while the game has no known match. */
  onMatch?: (match: MatchView | null) => void;
}

const overlayStyle: React.CSSProperties = {
  position: 'fixed',
  inset: 0,
  zIndex: 1100,
  display: 'flex',
  alignItems: 'center',
  justifyContent: 'center',
  // Dark enough to hide the result screen of the game that just ended.
  background: 'rgba(0, 0, 0, 0.88)',
  padding: '16px',
  boxSizing: 'border-box',
};

/**
 * The match around a game for a seated player: the score, a concede-the-match
 * button, the sideboarding screen between games, and the move to the next game.
 * Renders nothing when the game is not part of a match.
 *
 * The player token stays in the browser after the game or the match is over.
 * The server asks for it when the player offers a rematch from the result
 * screen. The lobby removes the tokens of finished games when it next loads.
 */
export function MatchPanel({ gameId, playerId, onMatch }: MatchPanelProps) {
  const client = useApiClient();
  const navigate = useNavigate();
  const { match, setMatch } = useMatch(gameId, playerId);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [confirmingConcede, setConfirmingConcede] = useState(false);

  useEffect(() => {
    onMatch?.(match);
  }, [match, onMatch]);

  useEffect(() => {
    if (!match || match.status !== MatchStatus.IN_GAME || match.currentGameId === gameId) return;
    const playerIdInMatch = adoptMatchSeat(match);
    if (!playerIdInMatch) return;
    // Move the seat to the new game before the route changes. The game page
    // reads the lobby store, and it would show "no seat" otherwise.
    useLobbyStore.setState({ gameId: match.currentGameId, playerId: playerIdInMatch });
    navigate(`/game/${encodeURIComponent(match.currentGameId)}`);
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
    setConfirmingConcede(false);
    void run((view) => client.concedeMatch({ matchId: view.matchId, gameId, playerId }));
  };

  return (
    <>
      <div className="match-bar" style={{ display: 'flex', gap: '12px', alignItems: 'center', flexWrap: 'wrap', padding: '4px 8px' }}>
        <MatchScore match={match} />
        {match.status !== MatchStatus.FINISHED && (
          <Button variant="danger" onClick={() => setConfirmingConcede(true)} disabled={busy} style={{ padding: '2px 10px' }}>
            {CONCEDE_MATCH_LABEL}
          </Button>
        )}
        {error && match.status !== MatchStatus.SIDEBOARDING && <span role="alert" style={{ color: 'var(--color-danger)' }}>{error}</span>}
      </div>
      {confirmingConcede && (
        <ConfirmDialog
          title={CONCEDE_MATCH_TITLE}
          message={CONCEDE_MATCH_MESSAGE}
          confirmLabel={CONCEDE_MATCH_LABEL}
          onConfirm={concede}
          onCancel={() => setConfirmingConcede(false)}
        />
      )}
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
