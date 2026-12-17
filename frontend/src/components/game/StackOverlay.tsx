import { useState } from 'react';
import { useGameStore } from '@/stores/gameStore';
import { StackCard } from './StackCard';

const STACK_PANEL_INSET = '8px';
export const STACK_PANEL_MAX_HEIGHT = `calc(100% - 2 * ${STACK_PANEL_INSET})`;

/**
 * The spells and abilities on the stack, newest first. It sits in the top
 * right corner of the element it is placed in, which must be positioned. The
 * pages put it over the table, clear of the status boxes above the table.
 */
export function StackOverlay() {
  const stack = useGameStore((s) => s.gameState?.stack);
  const [expanded, setExpanded] = useState(true);

  if (!stack || stack.length === 0) return null;

  return (
    <div
      data-stack-panel
      role="region"
      aria-label="Stack"
      className="focus-inside"
      style={{
        position: 'absolute', right: STACK_PANEL_INSET, top: STACK_PANEL_INSET,
        background: 'var(--color-surface)', border: '1px solid var(--color-border)',
        borderRadius: 'var(--radius)', padding: '8px', zIndex: 30,
        maxWidth: '270px', width: 'max-content',
        // A tall stack scrolls inside the table, so it never covers the buttons below the table.
        maxHeight: STACK_PANEL_MAX_HEIGHT, overflowY: 'auto', boxSizing: 'border-box',
        boxShadow: '0 4px 16px rgba(0,0,0,0.5)',
      }}
    >
      <button
        type="button"
        onClick={() => setExpanded(!expanded)}
        aria-expanded={expanded}
        style={{
          width: '100%',
          fontSize: '0.75rem', fontWeight: 700, color: 'var(--color-text-muted)',
          marginBottom: '6px', textTransform: 'uppercase', letterSpacing: '0.05em',
          cursor: 'pointer', display: 'flex', justifyContent: 'space-between',
          alignItems: 'center', gap: '16px', background: 'none', border: 'none', padding: 0,
          // The themes cut and skew every button, which clips the first letter of this text-only header.
          clipPath: 'none', transform: 'none',
        }}
      >
        <span>Stack ({stack.length})</span>
        <span aria-hidden="true" style={{ fontSize: '0.7rem' }}>{expanded ? '▾' : '▸'}</span>
      </button>
      {[...stack].reverse().map((entry, i) => (
        <div key={entry.objectId ?? i} data-stack-entry>
          {expanded ? (
            <StackCard entry={entry} index={i} total={stack.length} />
          ) : (
            <div style={{
              background: 'var(--color-bg-secondary)', borderRadius: '4px', padding: '4px 8px',
              marginBottom: i < stack.length - 1 ? '4px' : 0,
              fontSize: '0.75rem', borderLeft: '3px solid var(--color-gold)',
            }}>
              {entry.name}
            </div>
          )}
        </div>
      ))}
    </div>
  );
}