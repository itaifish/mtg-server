import type { ReactNode } from 'react';

interface WithShortcutProps {
  /** The key that presses the control, from `shortcutFor`. */
  shortcut: string | undefined;
  children: ReactNode;
}

/**
 * Shows the key hint beside a control. The hint stays outside the control, so
 * the control's name is its visible label. Screen readers get the key from
 * `aria-keyshortcuts` on the control.
 */
export function WithShortcut({ shortcut, children }: WithShortcutProps) {
  if (!shortcut) return <>{children}</>;
  return (
    <span className="with-shortcut">
      <kbd aria-hidden="true" className="shortcut-key">{shortcut}</kbd>
      {children}
    </span>
  );
}
