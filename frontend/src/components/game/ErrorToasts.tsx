import { useEffect } from 'react';

const AUTO_DISMISS_MS = 8000;

interface ErrorToastsProps {
  message: string | null;
  onDismiss: () => void;
}

/** Errors from rejected actions, shown where the player is already looking. */
/** Errors from rejected actions, shown where the player is already looking. */
export function ErrorToasts({ message, onDismiss }: ErrorToastsProps) {
  useEffect(() => {
    if (!message) return;
    const timer = window.setTimeout(onDismiss, AUTO_DISMISS_MS);
    return () => window.clearTimeout(timer);
  }, [message, onDismiss]);

  if (!message) return null;

  return (
    <div
      role="alert"
      aria-live="assertive"
      style={{
        position: 'absolute',
        top: '72px',
        right: '12px',
        zIndex: 120,
        maxWidth: '360px',
        display: 'flex',
        alignItems: 'flex-start',
        gap: '12px',
        padding: '12px 14px',
        borderRadius: 'var(--radius)',
        background: 'var(--color-danger)',
        color: 'var(--color-text)',
        boxShadow: '0 6px 20px rgba(0,0,0,0.45)',
      }}
    >
      <div>
        <div style={{ fontWeight: 700, marginBottom: '2px' }}>Action failed</div>
        <div style={{ fontSize: '0.85rem', lineHeight: 1.35 }}>{message}</div>
      </div>
      <button
        onClick={onDismiss}
        aria-label="Dismiss error"
        style={{
          background: 'none',
          border: 'none',
          color: 'inherit',
          cursor: 'pointer',
          fontSize: '1.1rem',
          padding: '0 2px',
        }}
      >
        ✕
      </button>
    </div>
  );
}