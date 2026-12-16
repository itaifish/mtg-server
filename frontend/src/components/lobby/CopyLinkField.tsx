import { useState } from 'react';
import { Button } from '@/components/shared';

export const COPIED_LABEL = 'Copied';
export const COPY_FAILED_LABEL = 'Copy the link by hand';

type CopyState = 'idle' | 'copied' | 'failed';

interface CopyLinkFieldProps {
  /** Names the field, and the copy button reads "Copy <label>". */
  label: string;
  url: string;
}

/** A read-only link with a button that copies it. */
export function CopyLinkField({ label, url }: CopyLinkFieldProps) {
  const [copyState, setCopyState] = useState<CopyState>('idle');

  const buttonLabel = {
    idle: `Copy ${label.toLowerCase()}`,
    copied: COPIED_LABEL,
    failed: COPY_FAILED_LABEL,
  } as const satisfies Record<CopyState, string>;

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
        aria-label={label}
        value={url}
        onFocus={(e) => e.currentTarget.select()}
        style={{ flex: '1 1 160px', minWidth: 0, fontSize: '0.8rem' }}
      />
      <Button variant="secondary" onClick={() => void handleCopy()}>{buttonLabel[copyState]}</Button>
    </div>
  );
}
