import { useState } from 'react';
import { Button } from '@/components/shared';
import type { ChooseNumberDecision } from '@/types/api';

interface ChooseNumberViewProps {
  decision: ChooseNumberDecision;
  submitting: boolean;
  onAnswer: (value: number) => void;
}

export function ChooseNumberView({ decision, submitting, onAnswer }: ChooseNumberViewProps) {
  const [value, setValue] = useState(decision.min);
  const clamp = (next: number) => Math.min(decision.max, Math.max(decision.min, next));

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '10px' }}>
      <div style={{ display: 'flex', alignItems: 'center', gap: '10px' }}>
        <Button
          variant="secondary"
          aria-label="Decrease"
          disabled={submitting || value <= decision.min}
          onClick={() => setValue((current) => clamp(current - 1))}
        >
          −
        </Button>
        <input
          type="range"
          aria-label="Chosen number"
          min={decision.min}
          max={decision.max}
          value={value}
          disabled={submitting}
          onChange={(event) => setValue(clamp(Number(event.target.value)))}
          style={{ flex: 1 }}
        />
        <Button
          variant="secondary"
          aria-label="Increase"
          disabled={submitting || value >= decision.max}
          onClick={() => setValue((current) => clamp(current + 1))}
        >
          +
        </Button>
        <input
          type="number"
          aria-label="Chosen number value"
          min={decision.min}
          max={decision.max}
          value={value}
          disabled={submitting}
          onChange={(event) => setValue(clamp(Number(event.target.value)))}
          style={{
            width: '72px',
            padding: '6px',
            background: 'var(--color-bg-secondary)',
            color: 'var(--color-text)',
            border: '1px solid var(--color-border)',
            borderRadius: 'var(--radius)',
          }}
        />
      </div>
      <div>
        <Button variant="primary" disabled={submitting} onClick={() => onAnswer(value)}>
          Confirm ({value})
        </Button>
      </div>
    </div>
  );
}
