import { useEffect, useState } from 'react';
import { ToastKind, useToastStore } from '@/stores/toastStore';
import type { Toast } from '@/stores/toastStore';

const AUTO_DISMISS_MS = 8000;

interface ToastLook {
  title: string;
  /** A screen reader interrupts for an alert and waits for a pause to read a status. */
  role: 'alert' | 'status';
  live: 'assertive' | 'polite';
  background: string;
  dismissLabel: string;
}

const TOAST_LOOKS = {
  [ToastKind.ERROR]: {
    title: 'Action failed',
    role: 'alert',
    live: 'assertive',
    background: 'var(--color-danger-fill, var(--color-danger))',
    dismissLabel: 'Dismiss error',
  },
  [ToastKind.NOTICE]: {
    title: 'Heads up',
    role: 'status',
    live: 'polite',
    background: 'var(--color-bg-tertiary)',
    dismissLabel: 'Dismiss notice',
  },
} as const satisfies Record<ToastKind, ToastLook>;

function ToastItem({ id, message, kind }: Toast) {
  const dismiss = useToastStore((state) => state.dismiss);
  const look = TOAST_LOOKS[kind];
  const [held, setHeld] = useState(false);

  // WCAG 2.2.1: the toast stays while the pointer rests on it or focus is inside it.
  useEffect(() => {
    if (held) return;
    const timer = window.setTimeout(() => dismiss(id), AUTO_DISMISS_MS);
    return () => window.clearTimeout(timer);
  }, [id, dismiss, held]);

  return (
    <div
      role={look.role}
      aria-live={look.live}
      onMouseEnter={() => setHeld(true)}
      onMouseLeave={() => setHeld(false)}
      onFocus={() => setHeld(true)}
      onBlur={() => setHeld(false)}
      style={{
        display: 'flex',
        alignItems: 'flex-start',
        gap: '12px',
        padding: '12px 14px',
        borderRadius: 'var(--radius)',
        border: '1px solid var(--color-border)',
        background: look.background,
        color: 'var(--color-text)',
        boxShadow: '0 6px 20px rgba(0,0,0,0.45)',
      }}
    >
      <div>
        <div style={{ fontWeight: 700, marginBottom: '2px' }}>{look.title}</div>
        <div style={{ fontSize: '0.85rem', lineHeight: 1.35 }}>{message}</div>
      </div>
      <button
        type="button"
        onClick={() => dismiss(id)}
        aria-label={look.dismissLabel}
        style={{
          background: 'none',
          border: 'none',
          color: 'inherit',
          cursor: 'pointer',
          fontSize: '1.1rem',
          padding: '0 2px',
        }}
      >
        <span aria-hidden="true">✕</span>
      </button>
    </div>
  );
}

/** Every game error and notice, from the one toast store the game store writes to. */
export function ErrorToasts() {
  const toasts = useToastStore((state) => state.toasts);

  return (
    <div
      className="toast-stack"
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
        <ToastItem key={toast.id} {...toast} />
      ))}
    </div>
  );
}
