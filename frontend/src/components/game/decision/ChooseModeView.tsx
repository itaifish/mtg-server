import { useState } from 'react';
import { Button } from '@/components/shared';
import type { ChooseModeDecision } from '@/types/api';

interface ChooseModeViewProps {
  decision: ChooseModeDecision;
  submitting: boolean;
  onAnswer: (indices: number[]) => void;
}

export function ChooseModeView({ decision, submitting, onAnswer }: ChooseModeViewProps) {
  const [selected, setSelected] = useState<number[]>([]);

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
      <div role="group" aria-label="Modes" style={{ display: 'flex', flexDirection: 'column', gap: '6px' }}>
        {decision.options.map((option, index) => (
          <Button
            key={`${option.label}-${index}`}
            variant={selected.includes(index) ? 'primary' : 'secondary'}
            aria-pressed={selected.includes(index)}
            disabled={submitting}
            onClick={() => toggle(index)}
            style={{ justifyContent: 'flex-start', textAlign: 'left' }}
          >
            {selected.includes(index) ? '✓ ' : ''}
            {option.label}
          </Button>
        ))}
      </div>
      <div>
        <Button variant="primary" disabled={submitting || !countValid} onClick={() => onAnswer(selected)}>
          Confirm ({selected.length})
        </Button>
      </div>
    </div>
  );
}
