import { Button } from '@/components/shared';
import { AUTOFOCUS, OVERLAY_BOTTOM } from './castingFrame';

const CAST_AS_CREATURE_LABEL = 'Cast as a creature';
const BESTOW_LABEL = 'Bestow onto a creature';
const NO_BESTOW_TARGET_HINT = 'No creature can be the target.';

interface BestowWayStepProps {
  heading: string;
  cardName: string;
  hasBestowTarget: boolean;
  onCancel: () => void;
  onChoose: (bestowed: boolean) => void;
}

/** CR 702.103a: asks whether to cast a card with bestow as a creature or bestow it onto one. */
export function BestowWayStep({ heading, cardName, hasBestowTarget, onCancel, onChoose }: BestowWayStepProps) {
  return (
    <div className="casting-panel" style={{
      position: 'absolute', bottom: OVERLAY_BOTTOM, left: '50%', transform: 'translateX(-50%)',
      background: 'var(--color-surface)', border: '1px solid var(--color-border)',
      borderRadius: 'var(--radius)', padding: '12px 16px', zIndex: 40,
      display: 'flex', flexDirection: 'column', gap: '8px', minWidth: 'min(280px, 90vw)',
      boxShadow: '0 4px 20px rgba(0,0,0,0.5)',
    }}>
      <div style={{ fontSize: '0.9rem', fontWeight: 600 }}>{heading}</div>
      <div style={{ fontSize: '0.8rem', color: 'var(--color-text-muted)' }}>
        {cardName} has bestow. A bestowed spell targets a creature and enchants it. Press Esc to cancel.
      </div>
      <div style={{ display: 'flex', gap: '6px', justifyContent: 'flex-end', flexWrap: 'wrap' }}>
        <Button variant="secondary" onClick={onCancel} style={{ fontSize: '0.8rem', padding: '6px 12px' }}>
          Cancel
        </Button>
        <Button
          variant="secondary"
          disabled={!hasBestowTarget}
          title={hasBestowTarget ? undefined : NO_BESTOW_TARGET_HINT}
          onClick={() => onChoose(true)}
          style={{ fontSize: '0.8rem', padding: '6px 12px' }}
        >
          {BESTOW_LABEL}
        </Button>
        <Button
          variant="primary"
          onClick={() => onChoose(false)}
          {...AUTOFOCUS}
          style={{ fontSize: '0.8rem', padding: '6px 12px' }}
        >
          {CAST_AS_CREATURE_LABEL}
        </Button>
      </div>
    </div>
  );
}
