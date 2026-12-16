import { useNavigate } from 'react-router-dom';
import type { MtgApiClient } from '@/api/client';
import type { PlayerInfo } from '@/types/models';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useGameStore } from '@/stores/gameStore';
import { Button } from '@/components/shared';
import { RematchButton } from '@/components/lobby/RematchButton';

interface GameOverOverlayProps {
  players: PlayerInfo[];
  client?: MtgApiClient | null;
}

export function GameOverOverlay({ players, client }: GameOverOverlayProps) {
  const navigate = useNavigate();
  const resetLobby = useLobbyStore((s) => s.reset);
  const resetGame = useGameStore((s) => s.reset);
  const playerId = useLobbyStore((s) => s.playerId);
  const winner = players.find((p) => p.lifeTotal > 0 && !p.hasLost);
  const result = winner
    ? winner.playerId === playerId
      ? 'You won!'
      : 'You lost.'
    : playerId
      ? 'The game is a draw.'
      : null;

  const handleBackToLobby = () => {
    resetLobby();
    resetGame();
    navigate('/');
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Game over"
      style={{
        position: 'absolute',
        inset: 0,
        background: 'var(--color-overlay, rgba(0,0,0,0.8))',
        display: 'flex',
        flexDirection: 'column',
        alignItems: 'center',
        justifyContent: 'center',
        gap: '16px',
        zIndex: 100,
      }}
    >
      <h1>Game Over</h1>
      {winner && <p style={{ fontSize: '1.2rem', margin: 0 }}>{winner.name} wins!</p>}
      {result && <p style={{ fontSize: '1rem', color: 'var(--color-text-muted)', margin: 0 }}>{result}</p>}
      <div style={{ display: 'flex', gap: '10px', alignItems: 'flex-start' }}>
        <RematchButton client={client} players={players} />
        <Button variant="secondary" onClick={handleBackToLobby}>Back to Lobby</Button>
      </div>
    </div>
  );
}
