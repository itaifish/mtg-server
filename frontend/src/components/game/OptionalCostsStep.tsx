import { Button } from '@/components/shared';
import { displayCost } from '@/utils/displayCost';
import type { OptionalCost } from '@/types/models';
import { ManaCost } from './ManaCost';
import { AUTOFOCUS, OVERLAY_BOTTOM } from './castingFrame';

const OPTIONAL_COSTS_HINT = 'Choose the optional costs to pay with this spell, then continue. Press Esc to cancel.';
const OPTIONAL_TOTAL_LABEL = 'Total cost:';
export const NOT_ENOUGH_MANA_HINT = 'Your mana pool and untapped lands cannot pay this cost too.';
export const LABEL_SEPARATOR = ', ';

export interface OptionalOffer {
  cost: OptionalCost;
  chosen: boolean;
  payable: boolean;
}

interface OptionalCostsStepProps {
  heading: string;
  offers: readonly OptionalOffer[];
  /** The total cost with the chosen optional costs. */
  manaCost: readonly string[];
  onToggle: (index: number) => void;
  onCancel: () => void;
  onContinue: () => void;
}

/** CR 601.2b: lets the caster choose the optional additional costs of a spell. */
export function OptionalCostsStep({ heading, offers, manaCost, onToggle, onCancel, onContinue }: OptionalCostsStepProps) {
  const unpayable = offers.filter((offer) => !offer.payable).map((offer) => offer.cost.label);
  return (
    <div className="casting-panel" style={{
      position: 'absolute', bottom: OVERLAY_BOTTOM, left: '50%', transform: 'translateX(-50%)',
      background: 'var(--color-surface)', border: '1px solid var(--color-border)',
      borderRadius: 'var(--radius)', padding: '12px 16px', zIndex: 40,
      display: 'flex', flexDirection: 'column', gap: '8px', minWidth: 'min(280px, 90vw)',
      boxShadow: '0 4px 20px rgba(0,0,0,0.5)',
    }}>
      <div style={{ fontSize: '0.9rem', fontWeight: 600 }}>{heading}</div>
      <div style={{ fontSize: '0.8rem', color: 'var(--color-text-muted)' }}>{OPTIONAL_COSTS_HINT}</div>
      <div role="group" aria-label="Optional costs" style={{ display: 'flex', gap: '4px', flexWrap: 'wrap' }}>
        {offers.map(({ cost, chosen, payable }) => {
          return (
            <Button
              key={cost.index}
              variant={chosen ? 'primary' : 'secondary'}
              aria-pressed={chosen}
              disabled={!payable}
              title={payable ? undefined : NOT_ENOUGH_MANA_HINT}
              onClick={() => onToggle(cost.index)}
              style={{ fontSize: '0.8rem', padding: '6px 12px', display: 'inline-flex', alignItems: 'center', gap: '4px' }}
            >
              {cost.label}
              {cost.manaCost.length > 0 && <ManaCost symbols={displayCost(cost.manaCost)} size={14} />}
            </Button>
          );
        })}
      </div>
      {unpayable.length > 0 && (
        <div style={{ fontSize: '0.75rem', color: 'var(--color-text-muted)' }}>
          {unpayable.join(LABEL_SEPARATOR)}: {NOT_ENOUGH_MANA_HINT}
        </div>
      )}
      <div role="status" style={{ display: 'flex', alignItems: 'center', gap: '6px', fontSize: '0.8rem' }}>
        <span>{OPTIONAL_TOTAL_LABEL}</span>
        <ManaCost symbols={displayCost(manaCost)} size={16} />
      </div>
      <div style={{ display: 'flex', gap: '6px', justifyContent: 'flex-end' }}>
        <Button variant="secondary" onClick={onCancel} style={{ fontSize: '0.8rem', padding: '6px 12px' }}>
          Cancel
        </Button>
        <Button
          variant="primary"
          onClick={onContinue}
          {...AUTOFOCUS}
          style={{ fontSize: '0.8rem', padding: '6px 12px' }}
        >
          Continue
        </Button>
      </div>
    </div>
  );
}
