import { useEffect } from 'react';
import { FOCUS_HOME_ATTRIBUTE } from './useOverlayFocus';

/**
 * WCAG 2.4.3: a button that the game takes away while it has focus, such as
 * the land just played or Pass Priority once the opponent has priority, would
 * leave focus on the page body, and the next Tab would start from the top of
 * the page. Focus goes to the element marked as the focus home instead, or to
 * `container` when the page has none. Focus the player moved away is left alone.
 */
export function useFocusFallback(container: HTMLElement | null): void {
  useEffect(() => {
    if (!container) return;
    let last: Element | null = null;

    const remember = (event: FocusEvent) => {
      last = event.target instanceof Element ? event.target : null;
    };
    const restore = () => {
      if (!last || last.isConnected || document.activeElement !== document.body) return;
      last = null;
      const home = container.querySelector<HTMLElement>(`[${FOCUS_HOME_ATTRIBUTE}]`) ?? container;
      home.focus({ preventScroll: true });
    };

    document.addEventListener('focusin', remember);
    const observer = new MutationObserver(restore);
    observer.observe(container, { childList: true, subtree: true });
    return () => {
      document.removeEventListener('focusin', remember);
      observer.disconnect();
    };
  }, [container]);
}
