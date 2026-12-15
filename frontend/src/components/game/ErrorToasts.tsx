import { useEffect } from 'react';
import { useToastStore } from '@/stores/toastStore';

const AUTO_DISMISS_MS = 8000;

function ToastItem({ id, message }: { id: number; message: string }) {
  const dismiss = useToastStore((state) => state.dismiss);

  useEffect(() => {
    const timer = window.setTimeout(() => dismiss(id), AUTO_DISMISS_MS);
    return () => window.clearTimeout(timer);
  }, [id, dismiss]);

  return (
    <div
      role="alert"
      aria-live="assertive"
      style={{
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
        onClick={() => dismiss(id)}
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

/** Every game error, from the one toast store the game store writes to. */
export function ErrorToasts() {
  const toasts = useToastStore((state) => state.toasts);

  return (
    <div
      style={{
        position: 'absolute',
        top: '72px',
        right: '12px',
        zIndex: 120,
        maxWidth: '360px',
        display: 'flex',
        flexDirection: 'column',
        gap: '8px',
      }}
    >
      {toasts.map((toast) => (
        <ToastItem key={toast.id} id={toast.id} message={toast.message} />
      ))}
    </div>
  );
}
