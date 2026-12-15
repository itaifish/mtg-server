import type { KeyboardEvent, ReactNode, RefObject } from 'react';
import { keepTabInside, useOverlayFocus } from '@/hooks/useOverlayFocus';

interface ModalProps {
  title: string;
  onClose: () => void;
  children: ReactNode;
  /** Takes focus on close when the control that opened the modal is gone. */
  returnFocusTo?: RefObject<HTMLElement | null>;
}

const overlayStyle: React.CSSProperties = {
  position: 'fixed', inset: 0, background: 'var(--color-overlay, rgba(0,0,0,0.7))',
  display: 'flex', alignItems: 'center', justifyContent: 'center', zIndex: 1000,
};

const panelStyle: React.CSSProperties = {
  background: 'var(--color-bg-secondary)', borderRadius: 'var(--radius)',
  border: 'var(--border-width) var(--border-style) var(--color-border)', padding: '24px',
  minWidth: 'min(320px, 90vw)', maxWidth: '90vw', maxHeight: '90vh', overflow: 'auto',
};

export function Modal({ title, onClose, children, returnFocusTo }: ModalProps) {
  const panelRef = useOverlayFocus<HTMLDivElement>({ active: true, returnTo: returnFocusTo });

  const handleKeyDown = (event: KeyboardEvent) => {
    if (event.key === 'Escape') {
      event.stopPropagation();
      onClose();
    } else if (event.key === 'Tab' && panelRef.current) {
      keepTabInside(event, panelRef.current);
    }
  };

  return (
    <div className="modal-overlay" style={overlayStyle} role="dialog" aria-modal="true" aria-label={title} onClick={onClose} onKeyDown={handleKeyDown}>
      <div ref={panelRef} tabIndex={-1} className="modal-panel" style={panelStyle} onClick={(e) => e.stopPropagation()}>
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: '16px' }}>
          <h2 style={{ margin: 0 }}>{title}</h2>
          <button type="button" onClick={onClose} aria-label="Close" style={{ background: 'none', border: 'none', color: 'var(--color-text)', fontSize: '1.4rem', cursor: 'pointer' }}><span aria-hidden="true">✕</span></button>
        </div>
        {children}
      </div>
    </div>
  );
}
