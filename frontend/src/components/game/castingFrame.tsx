import type { ReactNode } from 'react';
import { hasOpenDialog, useNumberShortcuts } from '@/hooks/useNumberShortcuts';
import { AUTOFOCUS_ATTRIBUTE, useOverlayFocus } from '@/hooks/useOverlayFocus';
import { aboveGameControls } from '@/hooks/useHeightVariable';

const CONTROLS_FALLBACK_PX = 52;
const OVERLAY_GAP_PX = 8;
export const OVERLAY_BOTTOM = aboveGameControls(CONTROLS_FALLBACK_PX, OVERLAY_GAP_PX);

/** The steps of paying for a spell or ability. Keyboard focus follows a change of step. */
export const CastStage = {
  WAY: 'way',
  OPTIONAL: 'optional',
  CHOICES: 'choices',
  AUTO_TAP: 'auto-tap',
  TARGETS: 'targets',
  PAY: 'pay',
} as const;

export const AUTOFOCUS = { [AUTOFOCUS_ATTRIBUTE]: '' };

interface CastingFrameProps {
  /** Names the spell or ability for a screen reader. */
  label: string;
  stage: string;
  children: ReactNode;
}

/**
 * Holds every step of a cast in one element, so keyboard focus moves into the
 * step on screen and goes back to the Actions list when the cast ends. The
 * number keys press the numbered targets.
 */
export function CastingFrame({ label, stage, children }: CastingFrameProps) {
  const ref = useOverlayFocus<HTMLDivElement>({ active: true, stage });
  useNumberShortcuts(ref, hasOpenDialog);
  return (
    <div ref={ref} role="group" aria-label={label} tabIndex={-1} className="casting-frame">
      {children}
    </div>
  );
}
