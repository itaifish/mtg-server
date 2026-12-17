import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useSettledValue } from '@/hooks/useSettledValue';
import { GameStatus } from '@/types/enums';

const NOT_WAITING = '';

/**
 * WCAG 4.1.3: tells a screen reader when the opponent gets priority. The
 * element stays in the page with no text while the player has priority, so the
 * text is a change to a live region that is already there. The turn hint, the
 * priority pill and the status box show the same on screen.
 */
export function WaitingForOpponent() {
  const gameState = useGameStore((s) => s.gameState);
  const playerId = useLobbyStore((s) => s.playerId);

  const inGame = gameState?.status === GameStatus.IN_PROGRESS;
  const priorityPlayerId = inGame ? gameState.priorityPlayerId : undefined;
  const waiting = priorityPlayerId !== undefined && priorityPlayerId !== playerId;
  const name = gameState?.players.find((player) => player.playerId === priorityPlayerId)?.name ?? 'opponent';
  const message = useSettledValue(waiting ? `Waiting for ${name}. They have priority.` : NOT_WAITING);

  if (!inGame) return null;

  return (
    <div role="status" aria-live="polite" className="sr-only">
      {message}
    </div>
  );
}
