import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameStatus } from '@/types/enums';

export function WaitingForOpponent() {
  const gameState = useGameStore((s) => s.gameState);
  const playerId = useLobbyStore((s) => s.playerId);

  if (!gameState || gameState.status !== GameStatus.IN_PROGRESS) return null;
  if (!gameState.priorityPlayerId || gameState.priorityPlayerId === playerId) return null;

  const priorityPlayer = gameState.players.find(
    (player) => player.playerId === gameState.priorityPlayerId,
  );
  const name = priorityPlayer?.name ?? 'opponent';

  return (
    <div
      role="status"
      aria-live="polite"
      aria-label={`Waiting for ${name}`}
      style={{
        position: 'absolute',
        top: '84px',
        left: '50%',
        transform: 'translateX(-50%)',
        zIndex: 20,
        pointerEvents: 'none',
        background: 'var(--color-surface)',
        border: '1px solid var(--color-border)',
        borderRadius: 'var(--radius)',
        padding: '10px 20px',
        textAlign: 'center',
        boxShadow: '0 4px 16px rgba(0,0,0,0.35)',
      }}
    >
      <div style={{ fontSize: '1.05rem', fontWeight: 700 }}>Waiting for {name}</div>
      <div style={{ fontSize: '0.8rem', color: 'var(--color-text-muted)', marginTop: '2px' }}>
        They have priority
      </div>
    </div>
  );
}