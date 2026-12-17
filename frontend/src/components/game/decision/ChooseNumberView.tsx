import { useState } from 'react';
import { Button } from '@/components/shared';
import type { ChooseNumberDecision } from '@/types/api';
import { useUiStore } from '@/stores/uiStore';
import { numberRange } from './promptText';

interface ChooseNumberViewProps {
  decision: ChooseNumberDecision;
  submitting: boolean;
  onAnswer: (value: number) => void;
}

export function ChooseNumberView({ decision, submitting, onAnswer }: ChooseNumberViewProps) {
  const clamp = (next: number) => Math.min(decision.max, Math.max(decision.min, next));
  const [value, setValue] = useState(() => clamp(useUiStore.getState().announcedX ?? decision.min));

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '10px' }}>
      <p style={{ margin: 0, fontSize: '0.85rem', color: 'var(--color-text-muted)' }}>{numberRange(decision)}</p>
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
            border: '1px solid var(--color-control-border, var(--color-border))',
            borderRadius: 'var(--radius)',
          }}
        />
      </div>
      <div>
        <Button variant="primary" disabled={submitting} onClick={() => { useUiStore.getState().setAnnouncedX(null); onAnswer(value); }}>
          Confirm ({value})
        </Button>
      </div>
    </div>
  );
}
