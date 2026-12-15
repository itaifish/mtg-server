import { Button, WithShortcut } from '@/components/shared';
import { shortcutFor, shortcutProps } from '@/hooks/useNumberShortcuts';

const YES_POSITION = 0;
const NO_POSITION = 1;

interface YesNoViewProps {
  submitting: boolean;
  onAnswer: (value: boolean) => void;
}

export function YesNoView({ submitting, onAnswer }: YesNoViewProps) {
  return (
    <div style={{ display: 'flex', gap: '8px' }}>
      <WithShortcut shortcut={shortcutFor(YES_POSITION)}>
        <Button variant="primary" disabled={submitting} onClick={() => onAnswer(true)} {...shortcutProps(YES_POSITION)}>
          Yes
        </Button>
      </WithShortcut>
      <WithShortcut shortcut={shortcutFor(NO_POSITION)}>
        <Button variant="secondary" disabled={submitting} onClick={() => onAnswer(false)} {...shortcutProps(NO_POSITION)}>
          No
        </Button>
      </WithShortcut>
    </div>
  );
}
