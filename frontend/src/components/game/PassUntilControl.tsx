import { useId, useState } from 'react';
import { Button } from '@/components/shared';
import { useGameActions } from '@/hooks/useGameActions';
import { useGameStore } from '@/stores/gameStore';
import { AutoPassMode } from '@/types/enums';
import {
  PASS_UNTIL_EMPTY_STACK_NOTE,
  PASS_UNTIL_MODES,
  PASS_UNTIL_NOTE,
  PASS_UNTIL_TEXT,
  isPassUntilMode,
} from './passUntil';
import type { PassUntilMode } from './passUntil';

const BUTTON_STYLE = { fontSize: '0.8rem', padding: '4px 10px' } as const;
const NOTE_STYLE = { color: 'var(--color-text-muted)', fontSize: '0.75rem', margin: 0, flexBasis: '100%' } as const;

interface PassUntilControlProps {
  /** True when the player has priority and may pass. */
  canPass: boolean;
}

/**
 * "Pass until": the server keeps passing priority for the player until the
 * chosen stop, so a long stack such as a storm turn takes one click. While the
 * server passes, the control says until when and offers to stop.
 */
export function PassUntilControl({ canPass }: PassUntilControlProps) {
  const { setAutoPass, isLoading } = useGameActions();
  const mode = useGameStore((s) => s.gameState?.autoPass);
  const stackIsEmpty = useGameStore((s) => (s.gameState?.stack ?? []).length === 0);
  const [open, setOpen] = useState(false);
  const toggleId = useId();
  const groupId = useId();
  const noteId = useId();

  if (isPassUntilMode(mode)) {
    return (
      <>
        <span role="status" style={{ fontSize: '0.8rem', fontWeight: 600 }}>{PASS_UNTIL_TEXT[mode].status}</span>
        <Button variant="secondary" disabled={isLoading} onClick={() => void setAutoPass(AutoPassMode.NONE)} style={BUTTON_STYLE}>
          Stop Passing
        </Button>
      </>
    );
  }
  if (!canPass) return null;

  const close = () => {
    setOpen(false);
    document.getElementById(toggleId)?.focus();
  };
  const choose = (stop: PassUntilMode) => {
    setOpen(false);
    void setAutoPass(stop);
  };

  return (
    <>
      <Button
        id={toggleId}
        variant="secondary"
        disabled={isLoading}
        aria-expanded={open}
        aria-controls={groupId}
        onClick={() => setOpen(!open)}
        title={PASS_UNTIL_NOTE}
        style={BUTTON_STYLE}
      >
        Pass Until…
      </Button>
      {open && (
        <div
          id={groupId}
          role="group"
          aria-label="Pass priority until"
          aria-describedby={noteId}
          onKeyDown={(event) => {
            if (event.key !== 'Escape') return;
            event.stopPropagation();
            close();
          }}
          style={{
            display: 'flex', flexWrap: 'wrap', gap: '6px', alignItems: 'center', padding: '6px',
            border: '1px solid var(--color-border)', borderRadius: 'var(--radius)', background: 'var(--color-surface)',
          }}
        >
          {PASS_UNTIL_MODES.map((stop, index) => {
            const blocked = stop === AutoPassMode.UNTIL_STACK_EMPTY && stackIsEmpty;
            return (
              <Button
                key={stop}
                variant="primary"
                autoFocus={index === 0 && !blocked}
                disabled={isLoading || blocked}
                title={blocked ? PASS_UNTIL_EMPTY_STACK_NOTE : undefined}
                onClick={() => choose(stop)}
                style={BUTTON_STYLE}
              >
                {PASS_UNTIL_TEXT[stop].option}
              </Button>
            );
          })}
          <p id={noteId} style={NOTE_STYLE}>{PASS_UNTIL_NOTE}</p>
        </div>
      )}
    </>
  );
}
