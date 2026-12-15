import { useEffect, useRef } from 'react';
import { useGameStore } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';
import type { GameLogEntry } from '@/types/api';
import { groupGameLog } from '@/utils/gameLogGroups';

const EMPTY_MESSAGE = 'Nothing has happened yet.';

interface GameLogPanelProps {
  events?: GameLogEntry[];
}

/** The latest game events from the server, oldest first, in a panel beside the board. */
export function GameLogPanel({ events }: GameLogPanelProps) {
  const storeEvents = useGameStore((state) => state.gameState?.recentEvents);
  const visible = useUiStore((state) => state.showGameLog);
  const toggle = useUiStore((state) => state.toggleGameLog);
  const listRef = useRef<HTMLDivElement>(null);
  const shown = events ?? storeEvents ?? [];
  const lastSequence = shown.length > 0 ? shown[shown.length - 1].sequence : null;

  useEffect(() => {
    const list = listRef.current;
    if (list) list.scrollTop = list.scrollHeight;
  }, [lastSequence, visible]);

  return (
    <section
      aria-label="Game log"
      className="game-log"
      style={{
        width: visible ? '260px' : 'auto',
        flexShrink: 0,
        minHeight: 0,
        alignSelf: visible ? 'stretch' : 'flex-start',
        margin: '0 8px 0 0',
        display: 'flex',
        flexDirection: 'column',
        background: 'var(--color-surface)',
        border: '1px solid var(--color-border)',
        borderRadius: 'var(--radius)',
        pointerEvents: 'auto',
      }}
    >
      <button
        type="button"
        aria-expanded={visible}
        onClick={toggle}
        style={{
          display: 'flex',
          justifyContent: 'space-between',
          gap: '8px',
          padding: '8px 10px',
          background: 'none',
          border: 'none',
          borderBottom: visible ? '1px solid var(--color-border)' : 'none',
          color: 'var(--color-text)',
          fontWeight: 700,
          fontSize: '0.8rem',
          cursor: 'pointer',
        }}
      >
        <span>Game Log</span>
        <span aria-hidden="true">{visible ? '▾' : '▸'}</span>
      </button>
      {/* The region stays mounted while collapsed, so a screen reader hears only the lines added after it reopens. */}
      <div
        ref={listRef}
        role="log"
        aria-live="polite"
        aria-relevant="additions"
        aria-atomic="false"
        aria-label="Game events"
        tabIndex={visible ? 0 : undefined}
        hidden={!visible}
        style={{ overflowY: 'auto', minHeight: 0 }}
      >
        <ol
          style={{
            margin: 0,
            padding: '8px 10px',
            listStyle: 'none',
            fontSize: '0.75rem',
            lineHeight: 1.45,
          }}
        >
          {shown.length === 0 && <li style={{ color: 'var(--color-text-muted)' }}>{EMPTY_MESSAGE}</li>}
          {groupGameLog(shown).map((group) => (
            <li
              key={group.lastSequence}
              style={group.isStepStart
                ? { margin: '6px 0 2px', color: 'var(--color-text-muted)', fontSize: '0.7rem' }
                : { marginBottom: '3px' }}
            >
              {group.text}{group.count > 1 ? ` (x${group.count})` : ''}
            </li>
          ))}
        </ol>
      </div>
    </section>
  );
}
