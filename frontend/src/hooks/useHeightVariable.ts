import { useLayoutEffect, useRef } from 'react';
import type { RefObject } from 'react';

/** The CSS variable that holds the height of the controls row under the game table. */
export const GAME_CONTROLS_HEIGHT_VAR = '--game-controls-height';

/**
 * The `bottom` of an overlay that must sit above the controls row, so it
 * never covers the player panel, the mana abilities or the pass buttons.
 * The row wraps onto more lines on a narrow screen, so its height is
 * measured rather than fixed. Before the first measurement the overlay uses
 * `fallbackPx`.
 */
export function aboveGameControls(fallbackPx: number, gapPx: number): string {
  return `calc(var(${GAME_CONTROLS_HEIGHT_VAR}, ${fallbackPx}px) + ${gapPx}px)`;
}

/**
 * Writes the height of the element to `variable` on its parent element, and
 * keeps it current as the element resizes.
 */
export function useHeightVariable<T extends HTMLElement>(variable: string): RefObject<T | null> {
  const ref = useRef<T | null>(null);

  useLayoutEffect(() => {
    const element = ref.current;
    const parent = element?.parentElement;
    if (!element || !parent) return;
    const write = () => parent.style.setProperty(variable, `${element.offsetHeight}px`);
    write();
    if (typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver(write);
    observer.observe(element);
    return () => {
      observer.disconnect();
      parent.style.removeProperty(variable);
    };
  }, [variable]);

  return ref;
}
