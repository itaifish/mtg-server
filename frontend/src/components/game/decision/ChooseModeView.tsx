import { useMemo, useState } from 'react';
import { Button, WithShortcut } from '@/components/shared';
import { shortcutFor, shortcutProps } from '@/hooks/useNumberShortcuts';
import type { ChooseModeDecision } from '@/types/api';
import { ManaCost } from '../ManaCost';
import { ConfirmBar } from './ConfirmBar';
import { APPLIES_FIRST, APPLIES_LATER, orderedEffect } from './effectOrder';
import { labelParts, optionRows } from './modeOptions';
import { modeRulesText } from './modeRulesText';
import { useCardOracle } from '../useCardOracle';

const OPTION_SYMBOL_SIZE = 16;

interface ChooseModeViewProps {
  decision: ChooseModeDecision;
  submitting: boolean;
  onAnswer: (indices: number[]) => void;
  /** The card whose modes these are, which gives each named mode its rules text. */
  sourceName?: string;
  /** CR 616.1: each option is a replacement or prevention effect, and the chosen one applies first. */
  effectOrder?: boolean;
}

function OptionLabel({ label }: { label: string }) {
  return (
    <span style={{ display: 'inline-flex', alignItems: 'center', gap: '4px', flexWrap: 'wrap' }}>
      {labelParts(label).map((part, position) => 'text' in part
        ? <span key={position}>{part.text}</span>
        : <ManaCost key={position} symbols={part.symbols} size={OPTION_SYMBOL_SIZE} />)}
    </span>
  );
}

export function ChooseModeView({ decision, submitting, onAnswer, sourceName, effectOrder = false }: ChooseModeViewProps) {
  const { data: source } = useCardOracle(sourceName);
  const [selected, setSelected] = useState<number[]>([]);
  const rows = useMemo(() => optionRows(decision.options, decision.max), [decision.options, decision.max]);

  const toggle = (index: number) => {
    setSelected((current) => {
      if (current.includes(index)) return current.filter((chosen) => chosen !== index);
      if (current.length >= decision.max) {
        if (decision.max !== 1) return current;
        return [index];
      }
      return [...current, index].sort((a, b) => a - b);
    });
  };

  const countValid = selected.length >= decision.min && selected.length <= decision.max;
  const countLabel = decision.min === decision.max ? `${decision.min}` : `${decision.min} to ${decision.max}`;

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '10px' }}>
      <div style={{ fontSize: '0.8rem', color: 'var(--color-text-muted)' }}>
        Choose {countLabel}. Selected {selected.length}.
      </div>
      <div role="group" aria-label="Options" style={{ display: 'flex', flexDirection: 'column', gap: '6px' }}>
        {rows.map((row, position) => {
          const index = row.indices[0];
          const chosen = selected.includes(index);
          const effect = effectOrder ? orderedEffect(row.label) : undefined;
          const rulesText = effect ? effect.detail : modeRulesText(source?.oracleText, row.label);
          return (
            <WithShortcut key={`${row.label}-${index}`} shortcut={shortcutFor(position)}>
              <Button
                variant={chosen ? 'primary' : 'secondary'}
                aria-pressed={chosen}
                disabled={submitting}
                onClick={() => toggle(index)}
                {...shortcutProps(position)}
                style={{ justifyContent: 'flex-start', textAlign: 'left', flex: 1 }}
              >
                <span style={{ display: 'flex', flexDirection: 'column', alignItems: 'flex-start', gap: '2px' }}>
                  <span>
                    {chosen ? '✓ ' : ''}
                    <OptionLabel label={effect?.title ?? row.label} />
                    {row.indices.length > 1 ? ` (x${row.indices.length})` : ''}
                  </span>
                  {rulesText && <span style={{ fontWeight: 400, fontSize: '0.8rem' }}>{rulesText}</span>}
                  {effect && selected.length > 0 && (
                    <span style={{ fontWeight: 400, fontSize: '0.8rem', fontStyle: 'italic' }}>
                      {chosen ? APPLIES_FIRST : APPLIES_LATER}
                    </span>
                  )}
                </span>
              </Button>
            </WithShortcut>
          );
        })}
      </div>
      <ConfirmBar>
        <Button variant="primary" disabled={submitting || !countValid} onClick={() => onAnswer(selected)}>
          Confirm ({selected.length})
        </Button>
      </ConfirmBar>
    </div>
  );
}
