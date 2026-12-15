import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { turnHint } from '@/utils/turnHint';
import { ActionsList } from './ActionsList';

/** A line that says what the player can do now, above the list of plays. */
export function TurnGuide() {
  const gameState = useGameStore((s) => s.gameState);
  const legalActions = useGameStore((s) => s.legalActions);
  const playerId = useLobbyStore((s) => s.playerId);

  if (!gameState || !playerId) return null;
  const hint = turnHint(gameState, playerId, legalActions);
  if (!hint) return null;

  return (
    <div
      className="turn-guide"
      style={{ display: 'flex', flexDirection: 'column', gap: '6px', padding: '6px 10px', background: 'var(--color-surface)', borderRadius: 'var(--radius)' }}
    >
      <p role="status" aria-live="polite" style={{ margin: 0, fontSize: '0.9rem', fontWeight: 600 }}>{hint}</p>
      <ActionsList />
    </div>
  );
}
