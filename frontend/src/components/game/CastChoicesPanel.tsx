import { useEffect, useRef, type KeyboardEvent } from 'react';
import { Button } from '@/components/shared';
import { ManaCost } from './ManaCost';
import { PHYREXIAN_LIFE } from '@/utils/manaPayment';

const X_KEY_STEPS: Readonly<Record<string, number>> = {
  ArrowUp: 1,
  ArrowRight: 1,
  ArrowDown: -1,
  ArrowLeft: -1,
};

export const FREE_COST_X_NOTE = 'A cost that needs no mana, such as exiling a card with mana value X, allows X up to';

const NO_MIN = 0;

interface StepperProps {
  label: string;
  value: number;
  min?: number;
  max: number;
  onChange: (value: number) => void;
}

function Stepper({ label, value, min = NO_MIN, max, onChange }: StepperProps) {
  const clamp = (next: number) => Math.min(max, Math.max(min, next));
  return (
    <div style={{ display: 'flex', alignItems: 'center', gap: '8px', fontSize: '0.85rem' }}>
      <span style={{ flex: 1 }}>{label}</span>
      <Button
        variant="secondary"
        aria-label={`Decrease ${label}`}
        disabled={value <= min}
        onClick={() => onChange(clamp(value - 1))}
        style={{ padding: '2px 8px' }}
      >
        −
      </Button>
      <span role="status" aria-label={`${label} value`} style={{ minWidth: '2ch', textAlign: 'center' }}>{value}</span>
      <Button
        variant="secondary"
        aria-label={`Increase ${label}`}
        disabled={value >= max}
        onClick={() => onChange(clamp(value + 1))}
        style={{ padding: '2px 8px' }}
      >
        +
      </Button>
    </div>
  );
}

export interface CastChoicesPanelProps {
  cardName: string;
  manaCost?: string[];
  /**
   * Present when the cost has {X}: the announced X, the largest X worth
   * announcing, and the largest X mana can pay. `max` is larger than
   * `payableMax` when an alternative cost that needs no mana can pay for the spell.
   * `min` is the smallest X worth announcing, and `note` says why.
   */
  x?: { value: number; min?: number; max: number; payableMax?: number; note?: string };
  /** The largest X counts creatures that can be tapped for convoke. */
  convoke?: boolean;
  /** Present when the cost has Phyrexian symbols: how many are paid with life, and how many can be. */
  phyrexianLife?: { value: number; max: number; total: number };
  onXChange: (x: number) => void;
  onPhyrexianLifeChange: (count: number) => void;
  onContinue: () => void;
  onCancel: () => void;
}

/** CR 601.2b: the caster announces X and how each Phyrexian symbol is paid. */
export function CastChoicesPanel({
  cardName,
  manaCost,
  x,
  convoke = false,
  phyrexianLife,
  onXChange,
  onPhyrexianLifeChange,
  onContinue,
  onCancel,
}: CastChoicesPanelProps) {
  const life = (phyrexianLife?.value ?? 0) * PHYREXIAN_LIFE;
  const dialogRef = useRef<HTMLDivElement>(null);
  useEffect(() => dialogRef.current?.focus(), []);
  const handleKeyDown = (event: KeyboardEvent) => {
    if (!x) return;
    const step = X_KEY_STEPS[event.key];
    if (step === undefined) {
      // WCAG 3.2.2: Enter on a button presses that button and nothing else.
      if (event.key === 'Enter' && !(event.target instanceof HTMLButtonElement)) onContinue();
      return;
    }
    event.preventDefault();
    onXChange(Math.min(x.max, Math.max(x.min ?? NO_MIN, x.value + step)));
  };
  return (
    <div
      role="dialog"
      aria-label={`Choices for ${cardName}`}
      tabIndex={-1}
      ref={dialogRef}
      onKeyDown={handleKeyDown}
      style={{
        position: 'absolute', bottom: '60px', left: '50%', transform: 'translateX(-50%)',
        background: 'var(--color-surface)', border: '1px solid var(--color-gold)',
        borderRadius: 'var(--radius)', padding: '12px 16px', zIndex: 40,
        display: 'flex', flexDirection: 'column', gap: '8px', minWidth: '280px',
        boxShadow: '0 4px 20px rgba(0,0,0,0.5)',
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center', gap: '8px', fontSize: '0.9rem', fontWeight: 600 }}>
        <span>Casting: {cardName}</span>
        <ManaCost symbols={manaCost} size={18} />
      </div>
      {x && (
        <>
          <Stepper label="X" value={x.value} min={x.min} max={x.max} onChange={onXChange} />
          <div style={{ fontSize: '0.8rem', color: 'var(--color-text-muted)' }}>
            {convoke
              ? `Your mana, untapped lands and untapped creatures pay for X up to ${x.max}. Each creature pays {1} or one mana of its color.`
              : `Your mana pool and untapped lands pay for X up to ${x.payableMax ?? x.max}.`}{' '}
            {x.payableMax !== undefined && x.max > x.payableMax && `${FREE_COST_X_NOTE} ${x.max}.`}{' '}
            {x.note && `${x.note} `}
            Use the arrow keys to change X.
          </div>
        </>
      )}
      {phyrexianLife && (
        <>
          <Stepper
            label={`Phyrexian symbols paid with life (of ${phyrexianLife.total})`}
            value={phyrexianLife.value}
            max={phyrexianLife.max}
            onChange={onPhyrexianLifeChange}
          />
          <div role="status" style={{ fontSize: '0.8rem', color: 'var(--color-text-muted)' }}>
            Life cost: {life}
          </div>
        </>
      )}
      <div style={{ display: 'flex', gap: '6px', justifyContent: 'flex-end' }}>
        <Button variant="secondary" onClick={onCancel} style={{ fontSize: '0.8rem', padding: '6px 12px' }}>
          Cancel
        </Button>
        <Button variant="primary" onClick={onContinue} style={{ fontSize: '0.8rem', padding: '6px 12px' }}>
          Continue
        </Button>
      </div>
    </div>
  );
}
