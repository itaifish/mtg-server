import { useEffect, useId, useState } from 'react';
import { useCardImage } from '@/hooks/useCardImage';
import { ManaCost } from './ManaCost';
import { useCardOracle } from './useCardOracle';
import type { CardInfo } from '@/types/api';

const HOVER_DELAY_MS = 200;
const CARD_WIDTH = 104;
const TO_BOTTOM_ARROW = '↓ ';
const TO_BOTTOM_MARK = 'To bottom';

interface MulliganHandProps {
  cards: CardInfo[];
  selectedIds: number[];
  selectable: boolean;
  onToggle: (objectId: number) => void;
}

function MulliganCard({
  card,
  selected,
  selectable,
  onToggle,
}: {
  card: CardInfo;
  selected: boolean;
  selectable: boolean;
  onToggle: () => void;
}) {
  const imageUrl = useCardImage(card.oracleId);
  const { data: oracle, loading } = useCardOracle(card.oracleId ? card.name : undefined);
  const [hovered, setHovered] = useState(false);
  const [showText, setShowText] = useState(false);
  const textId = useId();
  const shownOracle = showText && !loading ? oracle : null;

  useEffect(() => {
    if (!hovered) {
      setShowText(false);
      return;
    }
    const timer = window.setTimeout(() => setShowText(true), HOVER_DELAY_MS);
    return () => window.clearTimeout(timer);
  }, [hovered]);

  return (
    <span
      style={{ position: 'relative', display: 'inline-block' }}
      onMouseEnter={() => setHovered(true)}
      onMouseLeave={() => setHovered(false)}
      onFocus={() => setHovered(true)}
      onBlur={() => setHovered(false)}
      onKeyDown={(event) => {
        // WCAG 1.4.13: Escape takes the card text away and keeps focus on the card.
        if (event.key !== 'Escape' || !showText) return;
        event.stopPropagation();
        setHovered(false);
      }}
    >
      {/* WCAG 2.1.1: a card that cannot be picked still takes focus, so the keyboard shows its text too. WCAG 2.5.3: the name of the button is the text on it. */}
      <button
        type="button"
        data-hand-card={card.name}
        aria-pressed={selectable ? selected : undefined}
        aria-disabled={selectable ? undefined : true}
        aria-describedby={shownOracle ? textId : undefined}
        onClick={selectable ? onToggle : undefined}
        style={{
          width: CARD_WIDTH,
          padding: 0,
          background: selected ? 'var(--color-danger-fill, var(--color-danger))' : 'var(--color-bg-secondary)',
          border: selected ? '2px solid var(--color-danger)' : '1px solid var(--color-border)',
          borderRadius: 'var(--radius)',
          color: 'var(--color-text)',
          cursor: selectable ? 'pointer' : 'default',
          overflow: 'hidden',
        }}
      >
        {imageUrl ? (
          <img src={imageUrl} alt="" style={{ width: '100%', display: 'block' }} />
        ) : (
          <span aria-hidden="true" style={{ display: 'block', padding: '18px 6px', fontSize: '0.78rem' }}>{card.name}</span>
        )}
        <span style={{ display: 'block', padding: '4px 6px', fontSize: '0.7rem', fontWeight: 600 }}>
          {card.name}
        </span>
        {card.manaCost && card.manaCost.length > 0 && (
          <span style={{ display: 'flex', justifyContent: 'center', paddingBottom: '4px' }}>
            <ManaCost symbols={card.manaCost} size={12} />
          </span>
        )}
        {/* WCAG 1.4.1: the pick is marked with words, and the red fill only repeats it. */}
        {selected && (
          <span style={{ display: 'block', padding: '0 6px 4px', fontSize: '0.7rem', fontWeight: 800 }}>
            <span aria-hidden="true">{TO_BOTTOM_ARROW}</span>{TO_BOTTOM_MARK}
          </span>
        )}
      </button>
      {shownOracle && (
        <span
          id={textId}
          role="tooltip"
          style={{
            position: 'absolute',
            left: '100%',
            bottom: 0,
            marginLeft: '8px',
            width: '240px',
            zIndex: 60,
            padding: '10px 12px',
            textAlign: 'left',
            background: 'var(--color-surface)',
            border: '1px solid var(--color-border)',
            borderRadius: 'var(--radius)',
            boxShadow: '0 8px 24px rgba(0,0,0,0.5)',
            pointerEvents: 'none',
          }}
        >
          <span style={{ display: 'block', fontWeight: 700 }}>{shownOracle.name}</span>
          <span style={{ display: 'block', color: 'var(--color-text-muted)', fontSize: '0.75rem' }}>
            {shownOracle.typeLine}
          </span>
          <span style={{ display: 'block', whiteSpace: 'pre-line', fontSize: '0.75rem', marginTop: '4px' }}>
            {shownOracle.oracleText}
          </span>
        </span>
      )}
    </span>
  );
}

/** The opening hand as cards, so a keep or mulligan decision is made on the cards. */
export function MulliganHand({ cards, selectedIds, selectable, onToggle }: MulliganHandProps) {
  if (cards.length === 0) {
    return (
      <p style={{ margin: '8px 0', color: 'var(--color-text-muted)', fontSize: '0.85rem' }}>
        Drawing hand…
      </p>
    );
  }
  return (
    <div style={{ display: 'flex', gap: '8px', flexWrap: 'wrap', marginBottom: '10px' }}>
      {cards.map((card) => (
        <MulliganCard
          key={card.objectId}
          card={card}
          selected={selectedIds.includes(card.objectId)}
          selectable={selectable}
          onToggle={() => onToggle(card.objectId)}
        />
      ))}
    </div>
  );
}
