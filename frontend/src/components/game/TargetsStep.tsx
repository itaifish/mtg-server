import { Button, WithShortcut } from '@/components/shared';
import { shortcutFor, shortcutProps } from '@/hooks/useNumberShortcuts';
import { displayCost } from '@/utils/displayCost';
import type { SpellTarget } from '@/types/actions';
import { ManaCost } from './ManaCost';
import { AUTOFOCUS, OVERLAY_BOTTOM } from './castingFrame';
import { isTargetSelected } from './targeting';

const TARGET_COST_LABEL = 'Cost with these targets:';

interface TargetsStepProps {
  cardName: string;
  selected: SpellTarget[];
  candidates: SpellTarget[];
  labelOf: (target: SpellTarget) => string;
  /** How many targets the spell takes and how many are chosen. */
  countHint: string;
  xHint?: string;
  relationHint?: string;
  /** Set when the server asked for the targets because they change the cost. */
  targetCost?: { cost: readonly string[]; note?: string };
  firstOpen: number;
  enoughChosen: boolean;
  confirmFocused: boolean;
  confirmLabel: string;
  onAdd: (target: SpellTarget) => void;
  onRemove: (target: SpellTarget) => void;
  onCancel: () => void;
  onConfirm: () => void;
}

/** CR 601.2c: lets the caster choose the targets of a spell or ability, one requirement at a time. */
export function TargetsStep({
  cardName, selected, candidates, labelOf, countHint, xHint, relationHint, targetCost,
  firstOpen, enoughChosen, confirmFocused, confirmLabel, onAdd, onRemove, onCancel, onConfirm,
}: TargetsStepProps) {
  return (
    <div className="casting-panel" style={{
      position: 'absolute', bottom: OVERLAY_BOTTOM, left: '50%', transform: 'translateX(-50%)',
      background: 'var(--color-surface)', border: '1px solid var(--color-gold)',
      borderRadius: 'var(--radius)', padding: '12px 16px', zIndex: 40,
      display: 'flex', flexDirection: 'column', gap: '8px', minWidth: 'min(280px, 90vw)',
      boxShadow: '0 4px 20px rgba(0,0,0,0.5)',
    }}>
      <div style={{ fontSize: '0.9rem', fontWeight: 600 }}>
        Choose targets for {cardName}
      </div>
      <div style={{ fontSize: '0.8rem', color: 'var(--color-text-muted)' }}>
        {countHint} Press Esc to cancel.
      </div>
      {xHint && (
        <div style={{ fontSize: '0.8rem', color: 'var(--color-text-muted)' }}>{xHint}</div>
      )}
      {relationHint && (
        <div style={{ fontSize: '0.8rem', color: 'var(--color-text-muted)' }}>{relationHint}</div>
      )}
      {targetCost && (
        <>
          {targetCost.note && (
            <div style={{ fontSize: '0.8rem', color: 'var(--color-text-muted)' }}>{targetCost.note}</div>
          )}
          <div role="status" style={{ display: 'flex', alignItems: 'center', gap: '6px', fontSize: '0.8rem' }}>
            <span>{TARGET_COST_LABEL}</span>
            <ManaCost symbols={displayCost(targetCost.cost)} size={16} />
          </div>
        </>
      )}
      {candidates.length > 0 && (
        <div role="group" aria-label="Legal targets" style={{ display: 'flex', gap: '4px', flexWrap: 'wrap' }}>
          {candidates.map((target, index) => (
            <WithShortcut key={'player' in target ? `p-${target.player.playerId}` : `o-${target.object.objectId}`} shortcut={shortcutFor(index)}>
            <Button
              variant="secondary"
              onClick={() => onAdd(target)}
              disabled={isTargetSelected(selected, target)}
              aria-label={`Target ${labelOf(target)}`}
              {...shortcutProps(index)}
              {...(index === firstOpen ? AUTOFOCUS : {})}
              style={{ fontSize: '0.75rem', padding: '4px 10px' }}
            >
              {labelOf(target)}
            </Button>
            </WithShortcut>
          ))}
        </div>
      )}
      {selected.length > 0 && (
        <div role="group" aria-label="Chosen targets" style={{ display: 'flex', gap: '4px', flexWrap: 'wrap' }}>
          {selected.map((target, index) => (
            <button
              key={index}
              type="button"
              onClick={() => onRemove(target)}
              aria-label={`Remove target ${labelOf(target)}`}
              title="Remove this target"
              style={{
                fontSize: '0.75rem', background: 'var(--color-bg-secondary)', color: 'var(--color-text)',
                borderRadius: '4px', padding: '2px 6px', border: '1px solid var(--color-border)', cursor: 'pointer',
              }}
            >
              {labelOf(target)} <span aria-hidden="true">✕</span>
            </button>
          ))}
        </div>
      )}
      <div style={{ display: 'flex', gap: '6px', justifyContent: 'flex-end' }}>
        <Button variant="secondary" onClick={onCancel} style={{ fontSize: '0.8rem', padding: '6px 12px' }}>
          Cancel
        </Button>
        <Button
          variant="primary"
          disabled={!enoughChosen}
          onClick={onConfirm}
          {...(confirmFocused ? AUTOFOCUS : {})}
          style={{ fontSize: '0.8rem', padding: '6px 12px' }}
        >
          {confirmLabel}
        </Button>
      </div>
    </div>
  );
}
