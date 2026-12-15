import { useEffect, useRef } from 'react';
import { useGameStore } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';
import type { GameLogEntry } from '@/types/api';

const EMPTY_MESSAGE = 'Nothing has happened yet.';

interface GameLogPanelProps {
  events?: GameLogEntry[];
}

/** The latest game events from the server, oldest first, in a panel beside the board. */
export function GameLogPanel({ events }: GameLogPanelProps) {
  const storeEvents = useGameStore((state) => state.gameState?.recentEvents);
  const visible = useUiStore((state) => state.showGameLog);
  const toggle = useUiStore((state) => state.toggleGameLog);
  const listRef = useRef<HTMLOListElement>(null);
  const shown = events ?? storeEvents ?? [];
  const lastSequence = shown.length > 0 ? shown[shown.length - 1].sequence : null;

  useEffect(() => {
    const list = listRef.current;
    if (list) list.scrollTop = list.scrollHeight;
  }, [lastSequence, visible]);

  return (
    <section
      aria-label="Game log"
      style={{
        position: 'absolute',
        right: '8px',
        top: '72px',
        bottom: '88px',
        width: visible ? '300px' : 'auto',
        zIndex: 40,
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
      {visible && (
        <ol
          ref={listRef}
          style={{
            margin: 0,
            padding: '8px 10px 8px 30px',
            overflowY: 'auto',
            fontSize: '0.75rem',
            lineHeight: 1.45,
          }}
        >
          {shown.length === 0 && <li style={{ color: 'var(--color-text-muted)' }}>{EMPTY_MESSAGE}</li>}
          {shown.map((entry) => (
            <li key={entry.sequence} style={{ marginBottom: '3px' }}>
              {entry.text}
            </li>
          ))}
        </ol>
      )}
    </section>
  );
}
