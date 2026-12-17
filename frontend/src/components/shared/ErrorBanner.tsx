interface ErrorBannerProps {
  message: string;
  onDismiss: () => void;
}

export function ErrorBanner({ message, onDismiss }: ErrorBannerProps) {
  return (
    <div role="alert" style={{ background: 'var(--color-danger-fill, var(--color-danger))', color: 'var(--color-text)', padding: '8px 16px', borderRadius: 'var(--radius)', display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
      <span>{message}</span>
      <button type="button" onClick={onDismiss} aria-label="Dismiss error" style={{ background: 'none', border: 'none', color: 'var(--color-text)', cursor: 'pointer', fontSize: '1.1rem' }}><span aria-hidden="true">✕</span></button>
    </div>
  );
}
