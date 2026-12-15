import { useEffect } from 'react';
import type { RefObject } from 'react';

/** Number keys 1 to 9 pick the matching option. */
export const MAX_SHORTCUTS = 9;
export const SHORTCUT_ATTRIBUTE = 'data-shortcut';

const TYPING_TAGS: ReadonlySet<string> = new Set(['INPUT', 'TEXTAREA', 'SELECT']);
const DIALOG_SELECTOR = '[role="dialog"]';
const MODAL_DIALOG_SELECTOR = '[role="dialog"][aria-modal="true"]';

/** The key for the option at a zero-based position, when it has one. */
export function shortcutFor(index: number): string | undefined {
  return index >= 0 && index < MAX_SHORTCUTS ? String(index + 1) : undefined;
}

/** The attributes of a control that a number key presses. */
export function shortcutProps(index: number): { [SHORTCUT_ATTRIBUTE]?: string; 'aria-keyshortcuts'?: string } {
  const shortcut = shortcutFor(index);
  return shortcut ? { [SHORTCUT_ATTRIBUTE]: shortcut, 'aria-keyshortcuts': shortcut } : {};
}

export function hasOpenDialog(): boolean {
  return document.querySelector(DIALOG_SELECTOR) !== null;
}

export function hasModalDialog(): boolean {
  return document.querySelector(MODAL_DIALOG_SELECTOR) !== null;
}

function isTyping(target: EventTarget | null): boolean {
  return target instanceof HTMLElement && (target.isContentEditable || TYPING_TAGS.has(target.tagName));
}

/**
 * A number key presses the control inside `scope` that carries that number.
 * `isBlocked` says when another layer on screen has the number keys.
 */
export function useNumberShortcuts(scope: RefObject<HTMLElement | null>, isBlocked: () => boolean): void {
  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.altKey || event.ctrlKey || event.metaKey || event.repeat || isTyping(event.target)) return;
      if (!/^[1-9]$/.test(event.key) || isBlocked()) return;
      const control = scope.current?.querySelector<HTMLElement>(`[${SHORTCUT_ATTRIBUTE}="${event.key}"]`);
      if (!control || control.matches(':disabled')) return;
      event.preventDefault();
      control.click();
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [scope, isBlocked]);
}
