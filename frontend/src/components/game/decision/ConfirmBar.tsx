import type { ReactNode } from 'react';

/** The padding of the decision dialog, which the bar covers when it sticks to the bottom edge. */
export const DECISION_DIALOG_PADDING_PX = 14;
const BAR_GAP_PX = 8;

/**
 * The row with the confirm button of a decision. A long list of options
 * scrolls inside the dialog, and this row stays at the bottom edge, so the
 * button is on screen without scrolling.
 */
export function ConfirmBar({ children }: { children: ReactNode }) {
  return (
    <div
      className="decision-confirm-bar"
      style={{
        position: 'sticky',
        bottom: -DECISION_DIALOG_PADDING_PX,
        marginBottom: -DECISION_DIALOG_PADDING_PX,
        padding: `${BAR_GAP_PX}px 0 ${DECISION_DIALOG_PADDING_PX}px`,
        background: 'var(--color-surface)',
        zIndex: 2,
      }}
    >
      {children}
    </div>
  );
}
