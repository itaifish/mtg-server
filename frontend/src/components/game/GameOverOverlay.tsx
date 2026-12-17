import { useNavigate } from 'react-router-dom';
import type { MtgApiClient } from '@/api/client';
import type { GameClockInfo, MatchView } from '@/types/api';
import type { PlayerInfo } from '@/types/models';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useGameStore } from '@/stores/gameStore';
import { Button } from '@/components/shared';
import { AUTOFOCUS_ATTRIBUTE, keepTabInside, useOverlayFocus } from '@/hooks/useOverlayFocus';
import { RematchButton } from '@/components/lobby/RematchButton';
import { matchAllowsRematch, matchOutcomeLine } from '@/components/match/matchOutcome';
import { gameEndReason } from '@/utils/gameEndReason';

interface GameOverOverlayProps {
  players: PlayerInfo[];
  client?: MtgApiClient | null;
  /** The clocks of the game, to say when a player ran out of time. */
  clock?: GameClockInfo;
  /** The match the game belongs to. Missing for a game outside any match. */
  match?: MatchView | null;
}

const mutedLineStyle: React.CSSProperties = { fontSize: '1rem', color: 'var(--color-text-muted)', margin: 0 };

export function GameOverOverlay({ players, client, clock, match }: GameOverOverlayProps) {
  const navigate = useNavigate();
  const resetLobby = useLobbyStore((s) => s.reset);
  const resetGame = useGameStore((s) => s.reset);
  const playerId = useLobbyStore((s) => s.playerId);
  const gameId = useLobbyStore((s) => s.gameId);
  const matchLine = match && gameId ? matchOutcomeLine(match, gameId) : null;
  const winner = players.find((p) => p.lifeTotal > 0 && !p.hasLost);
  const result = winner
    ? winner.playerId === playerId
      ? 'You won!'
      : 'You lost.'
    : playerId
      ? 'The game is a draw.'
      : null;
  const reason = gameEndReason(players, clock);
  // WCAG 2.4.3: the overlay covers the game, so focus moves into it and Tab stays inside it. Focus
  // lands on the heading, so a Space meant for Pass Priority cannot press a button here.
  const overlayRef = useOverlayFocus<HTMLDivElement>({ active: true });

  const handleBackToLobby = () => {
    resetLobby();
    resetGame();
    navigate('/');
  };

  return (
    <div
      ref={overlayRef}
      tabIndex={-1}
      role="dialog"
      aria-modal="true"
      aria-label="Game over"
      onKeyDown={(event) => {
        if (event.key === 'Tab' && overlayRef.current) keepTabInside(event, overlayRef.current);
      }}
      style={{
        position: 'absolute',
        inset: 0,
        background: 'var(--color-overlay, rgba(0,0,0,0.8))',
        display: 'flex',
        flexDirection: 'column',
        alignItems: 'center',
        justifyContent: 'center',
        gap: '16px',
        padding: '16px',
        textAlign: 'center',
        zIndex: 100,
      }}
    >
      <h1 tabIndex={-1} {...{ [AUTOFOCUS_ATTRIBUTE]: '' }}>Game Over</h1>
      {winner && <p style={{ fontSize: '1.2rem', margin: 0 }}>{winner.name} wins!</p>}
      {result && <p style={mutedLineStyle}>{result}</p>}
      {reason && <p style={mutedLineStyle}>{reason}</p>}
      {matchLine && <p role="status" style={{ fontSize: '1rem', margin: 0 }}>{matchLine}</p>}
      <div style={{ display: 'flex', gap: '10px', alignItems: 'flex-start', flexWrap: 'wrap', justifyContent: 'center' }}>
        {matchAllowsRematch(match) && <RematchButton client={client} />}
        <Button variant="secondary" onClick={handleBackToLobby}>Back to Lobby</Button>
      </div>
    </div>
  );
}
