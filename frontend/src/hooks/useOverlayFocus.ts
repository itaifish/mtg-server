import { useEffect, useRef } from 'react';
import type { KeyboardEvent, RefObject } from 'react';

/** Marks the element that takes focus when a closed overlay has nowhere to return it. */
export const FOCUS_HOME_ATTRIBUTE = 'data-focus-home';
/** Marks the control inside an overlay that takes focus first. */
export const AUTOFOCUS_ATTRIBUTE = 'data-autofocus';

const FOCUSABLE_SELECTOR = [
  'a[href]',
  'button:not([disabled])',
  'input:not([disabled])',
  'select:not([disabled])',
  'textarea:not([disabled])',
  '[tabindex]:not([tabindex="-1"])',
].join(', ');

export function focusableElements(container: HTMLElement): HTMLElement[] {
  return Array.from(container.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR));
}

function canTakeFocus(element: Element | null | undefined): element is HTMLElement {
  return element instanceof HTMLElement
    && element !== document.body
    && element.isConnected
    && !element.matches(':disabled');
}

/**
 * Focus goes to the marked control, else to the first control inside the
 * container, else to the container when it can hold focus.
 */
export function focusInto(container: HTMLElement): void {
  const marked = container.querySelector<HTMLElement>(`[${AUTOFOCUS_ATTRIBUTE}]:not([disabled])`);
  const target = marked ?? focusableElements(container)[0] ?? (container.hasAttribute('tabindex') ? container : undefined);
  target?.focus();
}

/** Tab and Shift+Tab stay inside the panel and wrap at its ends. */
export function keepTabInside(event: KeyboardEvent, panel: HTMLElement): void {
  const controls = focusableElements(panel);
  if (controls.length === 0) {
    event.preventDefault();
    return;
  }
  const first = controls[0];
  const last = controls[controls.length - 1];
  const current = document.activeElement;
  // WCAG 2.1.2: focus can sit on the panel or on a heading inside it, which are not in the Tab order.
  const onControl = controls.some((control) => control === current);
  if (event.shiftKey && (current === first || !onControl)) {
    event.preventDefault();
    last.focus();
  } else if (!event.shiftKey && (current === last || !onControl)) {
    event.preventDefault();
    first.focus();
  }
}

function focusIsLost(): boolean {
  return !canTakeFocus(document.activeElement);
}

interface OverlayFocusOptions {
  /** True while the overlay is on screen. */
  active: boolean;
  /** Changes when the overlay shows a new step, so focus follows it. */
  stage?: string;
  /** Takes focus on close when the element that had it before is gone. */
  returnTo?: RefObject<HTMLElement | null>;
}

/**
 * Moves keyboard focus into an overlay when it opens or shows a new step, and
 * gives focus back when it closes. Focus the player moved elsewhere is left
 * alone.
 */
export function useOverlayFocus<T extends HTMLElement>({ active, stage, returnTo }: OverlayFocusOptions): RefObject<T | null> {
  const ref = useRef<T>(null);
  const previous = useRef<Element | null>(null);

  useEffect(() => {
    if (!active) return;
    const container = ref.current;
    previous.current = container?.contains(document.activeElement) ? null : document.activeElement;
    return () => {
      if (!focusIsLost()) return;
      const candidates = [
        previous.current,
        returnTo?.current,
        document.querySelector(`[${FOCUS_HOME_ATTRIBUTE}]`),
      ];
      candidates.find(canTakeFocus)?.focus();
    };
  }, [active, returnTo]);

  useEffect(() => {
    const container = ref.current;
    if (!active || !container) return;
    const current = document.activeElement;
    if (container.contains(current) && canTakeFocus(current)) return;
    focusInto(container);
  }, [active, stage]);

  return ref;
}
