import type { RefObject } from 'react';
import { Button, Modal } from '@/components/shared';

interface ConfirmDialogProps {
  title: string;
  message: string;
  confirmLabel: string;
  cancelLabel?: string;
  onConfirm: () => void;
  onCancel: () => void;
  /** Takes focus on close when the control that opened the dialog is gone. */
  returnFocusTo?: RefObject<HTMLElement | null>;
}

export function ConfirmDialog({
  title,
  message,
  confirmLabel,
  cancelLabel = 'Cancel',
  onConfirm,
  onCancel,
  returnFocusTo,
}: ConfirmDialogProps) {
  return (
    <Modal title={title} onClose={onCancel} returnFocusTo={returnFocusTo}>
      <p style={{ margin: '0 0 20px', lineHeight: 1.45 }}>{message}</p>
      <div style={{ display: 'flex', justifyContent: 'flex-end', gap: '8px' }}>
        <Button variant="secondary" onClick={onCancel}>{cancelLabel}</Button>
        <Button variant="danger" onClick={onConfirm}>{confirmLabel}</Button>
      </div>
    </Modal>
  );
}
