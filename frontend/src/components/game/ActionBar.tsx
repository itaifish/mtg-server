import { useState, useRef, useEffect } from 'react';
import { createPortal } from 'react-dom';
import { LegalActionType, GameStatus } from '@/types/enums';
import type { LegalAction } from '@/types/models';
import type { ActionInput } from '@/types/actions';
import type { GamePhase } from '@/types/enums';
import { useGameActions } from '@/hooks/useGameActions';
import { useUiStore } from '@/stores/uiStore';
import { useGameStore } from '@/stores/gameStore';
import { Button } from '@/components/shared';
import { useOverlayFocus } from '@/hooks/useOverlayFocus';
import { ConfirmDialog } from './ConfirmDialog';
import { PassUntilControl } from './PassUntilControl';

export const PASS_TURN_BLOCKED = 'Something is on the stack. Pass priority to let it resolve first.';
const PASS_TURN_TITLE = 'Pass until something goes on the stack or the turn ends';

export const HOLD_PRIORITY_TEXT = {
  off: { label: 'Hold Priority', title: 'Keep priority after you cast a spell or activate an ability, so you can respond to it first.' },
  on: { label: 'Holding Priority', title: 'You keep priority after you cast a spell or activate an ability. Press to stop holding it.' },
} as const satisfies Record<'off' | 'on', { label: string; title: string }>;

const CONCEDE_CONFIRM_MESSAGE = 'You will leave this game and your opponent will win. This cannot be undone.';
export const CONCEDE_MATCH_GAME_MESSAGE =
  'You lose this game. The match goes on to its next game unless this game decides it. '
  + 'To end the whole match, use Concede match instead. This cannot be undone.';

interface ActionBarProps {
  legalActions: LegalAction[];
  isMyTurn: boolean;
  isSubmitting: boolean;
  onAction: (action: ActionInput) => void;
  gameStatus?: GameStatus;
  /** The next configured stop, or null when no phase is set as a stop. */
  nextStopPhase?: GamePhase | null;
  onPassToNextStop?: () => void;
  /** True when the game is one game of a match, so conceding it does not end the match. */
  inMatch?: boolean;
}

/** Actions handled by dedicated panels or drag-to-play */
const hiddenActions = new Set<string>([
  LegalActionType.CHOOSE_FIRST_PLAYER,
  LegalActionType.KEEP_HAND,
  LegalActionType.MULLIGAN,
  LegalActionType.REVEAL_OPENING_HAND,
  LegalActionType.DECLARE_ATTACKERS,
  LegalActionType.DECLARE_BLOCKERS,
  LegalActionType.ACTIVATE_MANA_ABILITY,
  LegalActionType.ACTIVATE_ABILITY,
  LegalActionType.CAST_SPELL,
  LegalActionType.PLAY_LAND,
  LegalActionType.CONCEDE,
  LegalActionType.PASS_PRIORITY,
  LegalActionType.MAKE_CHOICE,
]);

const actionLabels: Record<string, string> = {
  [LegalActionType.PASS_PRIORITY]: 'Pass Priority',
  [LegalActionType.PLAY_LAND]: 'Play Land',
  [LegalActionType.CAST_SPELL]: 'Cast Spell',
  [LegalActionType.ACTIVATE_MANA_ABILITY]: 'Activate Mana',
  [LegalActionType.DECLARE_ATTACKERS]: 'Declare Attackers',
  [LegalActionType.DECLARE_BLOCKERS]: 'Declare Blockers',
  [LegalActionType.CHOOSE_FIRST_PLAYER]: 'Choose First',
  [LegalActionType.KEEP_HAND]: 'Keep Hand',
  [LegalActionType.MULLIGAN]: 'Mulligan',
  [LegalActionType.CONCEDE]: 'Concede',
};

function buildSimpleAction(action: LegalAction): ActionInput | null {
  switch (action.actionType) {
    case LegalActionType.PASS_PRIORITY: return { passPriority: {} };
    case LegalActionType.KEEP_HAND: return { keepHand: {} };
    case LegalActionType.MULLIGAN: return { mulligan: {} };
    case LegalActionType.CONCEDE: return { concede: {} };
    case LegalActionType.PLAY_LAND: return action.objectId !== undefined ? { playLand: { objectId: action.objectId } } : null;
    default: return null;
  }
}

export function ActionBar({
  legalActions,
  isMyTurn,
  isSubmitting,
  onAction,
  gameStatus,
  nextStopPhase,
  onPassToNextStop,
  inMatch = false,
}: ActionBarProps) {
  const { passPriority, concede, setAutoPass, isLoading } = useGameActions();
  const autoPassMode = useUiStore((s) => s.autoPassMode);
  const holdPriority = useUiStore((s) => s.holdPriority);
  const toggleHoldPriority = useUiStore((s) => s.toggleHoldPriority);
  const autoPassWhenIdle = useUiStore((s) => s.autoPassWhenIdle);
  const stackIsEmpty = useGameStore((s) => (s.gameState?.stack ?? []).length === 0);
  const toggleAutoPassWhenIdle = useUiStore((s) => s.toggleAutoPassWhenIdle);
  const [menuOpen, setMenuOpen] = useState(false);
  const [confirmConcede, setConfirmConcede] = useState(false);
  const menuBtnRef = useRef<HTMLButtonElement>(null);
  const menuRef = useOverlayFocus<HTMLDivElement>({ active: menuOpen, returnTo: menuBtnRef });
  const [menuPos, setMenuPos] = useState({ top: 0, left: 0 });

  useEffect(() => {
    if (menuOpen && menuBtnRef.current) {
      const rect = menuBtnRef.current.getBoundingClientRect();
      setMenuPos({ top: rect.top - 4, left: rect.right - 120 });
    }
  }, [menuOpen]);
  const isPregame = gameStatus === GameStatus.CHOOSING_PLAY_ORDER || gameStatus === GameStatus.MULLIGAN;
  const canPass = legalActions.some((la) => la.actionType === LegalActionType.PASS_PRIORITY);
  const isAutoPassing = autoPassMode !== 'NONE';
  const holdText = HOLD_PRIORITY_TEXT[holdPriority ? 'on' : 'off'];

  // During pregame, show all actions as buttons
  const visibleActions = isPregame
    ? legalActions.filter((la) => la.actionType !== LegalActionType.CONCEDE)
    : legalActions.filter((la) => !hiddenActions.has(la.actionType));

  return (
    <div className="panel action-bar" style={{ display: 'flex', gap: '6px', padding: '6px 10px', background: 'var(--color-bg-secondary)', borderRadius: 'var(--radius)', alignItems: 'center', flexWrap: 'wrap' }} role="toolbar" aria-label="Game actions">
      {!isMyTurn && !isPregame && <span style={{ color: 'var(--color-text-muted)', fontSize: '0.8rem' }}>Waiting…</span>}

      {/* Pregame / other visible actions */}
      {visibleActions.map((la, i) => {
        const actionInput = buildSimpleAction(la);
        const disabledReason = !actionInput
          ? (la.description ?? 'Use the game board or the matching panel for this action.')
          : undefined;
        return (
          <Button
            key={`${la.actionType}-${la.objectId ?? i}`}
            variant="secondary"
            disabled={!actionInput || isSubmitting}
            loading={isSubmitting}
            onClick={() => actionInput && onAction(actionInput)}
            title={disabledReason}
            style={{ fontSize: '0.8rem', padding: '4px 10px' }}
          >
            {actionLabels[la.actionType] ?? la.actionType}
          </Button>
        );
      })}

      {/* Pass Priority + Pass Turn + Cancel buttons */}
      {!isPregame && canPass && !isAutoPassing && (
        <>
          <Button variant="primary" disabled={isLoading} onClick={() => passPriority()} title="Shortcut: Space" aria-keyshortcuts="Space" style={{ fontSize: '0.8rem', padding: '4px 10px' }}>
            Pass Priority
          </Button>
          <Button variant="primary" disabled={isLoading || !stackIsEmpty} title={stackIsEmpty ? PASS_TURN_TITLE : PASS_TURN_BLOCKED} onClick={() => {
            useUiStore.getState().setAutoPassMode('UNTIL_STACK_OR_TURN');
            setAutoPass('UNTIL_STACK_OR_TURN');
          }} style={{ fontSize: '0.8rem', padding: '4px 10px' }}>
            Pass Turn
          </Button>
          {nextStopPhase && onPassToNextStop && (
            <Button variant="secondary" disabled={isLoading} onClick={onPassToNextStop} style={{ fontSize: '0.8rem', padding: '4px 10px' }} title="Pass until the next phase set as a stop">
              Next Stop ({nextStopPhase.replace(/_/g, ' ')})
            </Button>
          )}
        </>
      )}
      {!isPregame && !isAutoPassing && <PassUntilControl canPass={canPass} />}
      {!isPregame && (
        <Button
          variant={holdPriority ? 'primary' : 'secondary'}
          aria-pressed={holdPriority}
          disabled={isLoading}
          onClick={toggleHoldPriority}
          title={holdText.title}
          style={{ fontSize: '0.8rem', padding: '4px 10px' }}
        >
          {holdText.label}
        </Button>
      )}
      {!isPregame && (
        <Button
          variant={autoPassWhenIdle ? 'primary' : 'secondary'}
          aria-pressed={autoPassWhenIdle}
          onClick={toggleAutoPassWhenIdle}
          title="Passes for you until something needs you: a spell on the stack, attackers or blockers to declare, your main phases, or a step you marked as a stop."
          style={{ fontSize: '0.8rem', padding: '4px 10px' }}
        >
          Skip idle steps
        </Button>
      )}
      {!isPregame && isAutoPassing && (
        <>
          {canPass && (
            <Button variant="primary" disabled={isLoading} onClick={() => passPriority()} style={{ fontSize: '0.8rem', padding: '4px 10px' }}>
              Pass Priority
            </Button>
          )}
          <Button variant="secondary" onClick={() => {
          useUiStore.getState().cancelAutoPass();
          setAutoPass('NONE');
        }} style={{ fontSize: '0.8rem', padding: '4px 10px', color: 'var(--color-danger-text, var(--color-danger))' }}>
          Cancel Auto-Pass
        </Button>
        </>
      )}

      {/* Menu button with concede hidden inside */}
      {!isPregame && (
        <>
          <button ref={menuBtnRef} type="button" onClick={() => setMenuOpen(!menuOpen)} aria-label="More actions" aria-expanded={menuOpen} style={{ fontSize: '0.8rem', padding: '4px 8px', background: 'var(--color-surface)', border: '1px solid var(--color-border)', borderRadius: 'var(--radius)', color: 'var(--color-text)', cursor: 'pointer' }}>
            <span aria-hidden="true">⋯</span>
          </button>
          {menuOpen && createPortal(
            <div
              ref={menuRef}
              role="group"
              aria-label="More actions"
              onKeyDown={(event) => {
                if (event.key !== 'Escape' && event.key !== 'Tab') return;
                event.stopPropagation();
                event.preventDefault();
                setMenuOpen(false);
                menuBtnRef.current?.focus();
              }}
              style={{
                position: 'fixed', top: menuPos.top, left: menuPos.left, transform: 'translateY(-100%)',
                background: 'var(--color-surface)', border: '1px solid var(--color-border)',
                borderRadius: '4px', padding: '4px', zIndex: 9999, minWidth: '120px',
                boxShadow: '0 4px 16px rgba(0,0,0,0.5)',
              }}
            >
              <button
                type="button"
                onClick={() => { setConfirmConcede(true); setMenuOpen(false); }}
                disabled={isLoading}
                style={{
                  width: '100%', padding: '6px 12px', background: 'none', border: 'none',
                  color: 'var(--color-danger-text, var(--color-danger))', cursor: 'pointer', fontSize: '0.8rem', textAlign: 'left',
                  borderRadius: '4px',
                }}
                onMouseOver={(e) => { e.currentTarget.style.background = 'var(--color-bg-secondary)'; }}
                onMouseOut={(e) => { e.currentTarget.style.background = 'none'; }}
              >
                Concede
              </button>
            </div>,
            document.body,
          )}
        </>
      )}
      {confirmConcede && (
        <ConfirmDialog
          title="Concede game?"
          message={inMatch ? CONCEDE_MATCH_GAME_MESSAGE : CONCEDE_CONFIRM_MESSAGE}
          confirmLabel="Concede"
          returnFocusTo={menuBtnRef}
          onConfirm={() => {
            void concede();
            setConfirmConcede(false);
          }}
          onCancel={() => setConfirmConcede(false)}
        />
      )}
    </div>
  );
}
