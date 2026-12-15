import { useState } from 'react';
import { Button } from '@/components/shared';
import { watchUrl } from '@/components/spectate/watchLink';

export const COPIED_LABEL = 'Copied';
export const COPY_FAILED_LABEL = 'Copy the link by hand';

type CopyState = 'idle' | 'copied' | 'failed';

const COPY_BUTTON_LABEL = {
  idle: 'Copy watch link',
  copied: COPIED_LABEL,
  failed: COPY_FAILED_LABEL,
} as const satisfies Record<CopyState, string>;

interface WatchLinkFieldProps {
  gameId: string;
}

/** A link anyone can open to watch the game. It carries no player token. */
export function WatchLinkField({ gameId }: WatchLinkFieldProps) {
  const [copyState, setCopyState] = useState<CopyState>('idle');
  const url = watchUrl(gameId);

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(url);
      setCopyState('copied');
    } catch {
      setCopyState('failed');
    }
  };

  return (
    <div style={{ display: 'flex', gap: '8px', alignItems: 'center', flexWrap: 'wrap' }}>
      <input
        readOnly
        aria-label="Watch link"
        value={url}
        onFocus={(e) => e.currentTarget.select()}
        style={{ flex: '1 1 160px', minWidth: 0, fontSize: '0.8rem' }}
      />
      <Button variant="secondary" onClick={() => void handleCopy()}>{COPY_BUTTON_LABEL[copyState]}</Button>
    </div>
  );
}
