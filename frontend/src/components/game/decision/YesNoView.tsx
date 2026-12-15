import { Button } from '@/components/shared';

interface YesNoViewProps {
  submitting: boolean;
  onAnswer: (value: boolean) => void;
}

export function YesNoView({ submitting, onAnswer }: YesNoViewProps) {
  return (
    <div style={{ display: 'flex', gap: '8px' }}>
      <Button variant="primary" disabled={submitting} onClick={() => onAnswer(true)}>
        Yes
      </Button>
      <Button variant="secondary" disabled={submitting} onClick={() => onAnswer(false)}>
        No
      </Button>
    </div>
  );
}
