import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import { useSettledValue } from '@/hooks/useSettledValue';
import { AutoPassMode } from '@/types/enums';
import { turnHint } from '@/utils/turnHint';
import { ActionsList } from './ActionsList';

const hintStyle: React.CSSProperties = { margin: 0, fontSize: '0.9rem', fontWeight: 600 };

/**
 * A line that says what the player can do now, above the list of plays.
 *
 * WCAG 4.1.3: a screen reader hears the line only when the player has to act
 * and the line has settled. While the player waits, the game log speaks, and a
 * decision is announced by its dialog. The line is in one element at a time.
 */
export function TurnGuide() {
  const gameState = useGameStore((s) => s.gameState);
  const legalActions = useGameStore((s) => s.legalActions);
  const playerId = useLobbyStore((s) => s.playerId);
  const autoPassMode = useUiStore((s) => s.autoPassMode);

  const hint = gameState && playerId ? turnHint(gameState, playerId, legalActions) : '';
  const settledHint = useSettledValue(hint);

  if (!gameState || !playerId || !hint) return null;

  const playerActs = !gameState.pendingDecision && gameState.priorityPlayerId === playerId && autoPassMode === AutoPassMode.NONE;
  const spoken = playerActs && settledHint === hint;

  return (
    <div
      className="turn-guide"
      style={{ display: 'flex', flexDirection: 'column', gap: '6px', padding: '6px 10px', background: 'var(--color-surface)', borderRadius: 'var(--radius)' }}
    >
      <div>
        <p role="status" aria-live="polite" style={hintStyle}>{spoken ? hint : ''}</p>
        {!spoken && <p style={hintStyle}>{hint}</p>}
      </div>
      <ActionsList />
    </div>
  );
}
