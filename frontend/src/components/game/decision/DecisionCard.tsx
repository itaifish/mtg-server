import { useEffect, useId, useState } from 'react';
import { useCardImage } from '@/hooks/useCardImage';
import { shortcutFor, shortcutProps } from '@/hooks/useNumberShortcuts';
import { ManaCost } from '../ManaCost';
import { useCardOracle } from '../useCardOracle';
import type { CardInfo } from '@/types/api';

const CARD_WIDTH = 112;
const HOVER_DELAY_MS = 200;

interface DecisionCardProps {
  card: CardInfo;
  selected: boolean;
  disabled?: boolean;
  onSelect: () => void;
  /** The zero-based place of the card among the choices, for its number key. */
  shortcutPosition?: number;
}

/**
 * One candidate card in a decision. The pointer resting on it shows the full
 * card and its oracle text beside the dialog, and clicking it selects it.
 */
export function DecisionCard({ card, selected, disabled, onSelect, shortcutPosition }: DecisionCardProps) {
  const imageUrl = useCardImage(card.oracleId);
  const { data: oracle, loading } = useCardOracle(card.oracleId ? card.name : undefined);
  const [hovered, setHovered] = useState(false);
  const [showPreview, setShowPreview] = useState(false);
  const previewId = useId();
  const shownOracle = showPreview && !loading ? oracle : null;
  const shortcut = shortcutPosition === undefined ? undefined : shortcutFor(shortcutPosition);

  useEffect(() => {
    if (!hovered) {
      setShowPreview(false);
      return;
    }
    const timer = window.setTimeout(() => setShowPreview(true), HOVER_DELAY_MS);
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
        if (event.key !== 'Escape' || !showPreview) return;
        event.stopPropagation();
        setHovered(false);
      }}
    >
      {shortcut && (
        <kbd aria-hidden="true" className="shortcut-key" style={{ position: 'absolute', top: '4px', left: '4px', zIndex: 1, background: 'var(--color-bg)' }}>
          {shortcut}
        </kbd>
      )}
      <button
        type="button"
        aria-pressed={selected}
        aria-describedby={shownOracle ? previewId : undefined}
        disabled={disabled}
        onClick={onSelect}
        {...(shortcutPosition === undefined ? {} : shortcutProps(shortcutPosition))}
        style={{
          width: CARD_WIDTH,
          padding: 0,
          background: 'var(--color-bg-secondary)',
          border: selected ? '2px solid var(--color-gold)' : '1px solid var(--color-border)',
          borderRadius: 'var(--radius)',
          color: 'var(--color-text)',
          cursor: disabled ? 'not-allowed' : 'pointer',
          opacity: disabled && !selected ? 0.55 : 1,
          overflow: 'hidden',
        }}
      >
        {imageUrl ? (
          <img
            src={imageUrl}
            // The caption under the image names the card, so the image adds no words to the button.
            alt=""
            style={{ width: '100%', borderRadius: 'var(--radius)', display: 'block' }}
          />
        ) : (
          <span aria-hidden="true" style={{ display: 'block', padding: '20px 6px', fontSize: '0.8rem' }}>{card.name}</span>
        )}
        <span style={{ display: 'block', padding: '4px 6px', fontSize: '0.72rem' }}>
          <span style={{ display: 'block', fontWeight: 600 }}>{card.name}</span>
          {card.manaCost && card.manaCost.length > 0 && (
            <span style={{ display: 'flex', justifyContent: 'center', marginTop: '4px' }}>
              <ManaCost symbols={card.manaCost} size={14} />
            </span>
          )}
        </span>
      </button>
      {shownOracle && (
        <span
          id={previewId}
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
