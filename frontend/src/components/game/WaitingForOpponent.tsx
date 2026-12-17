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

  // The turn hint, the priority pill and the status box already say who acts,
  // so this status is for screen readers and covers nothing on screen.
  return (
    <div role="status" aria-live="polite" aria-label={`Waiting for ${name}`} className="sr-only">
      Waiting for {name}. They have priority.
    </div>
  );
}
