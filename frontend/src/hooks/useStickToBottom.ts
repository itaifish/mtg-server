import { useCallback, useEffect, useLayoutEffect, useRef } from 'react';
import type { RefObject } from 'react';

/** How close to the bottom, in pixels, still counts as reading the newest line. */
export const STICK_TO_BOTTOM_SLACK_PX = 24;

function scrollToBottom(element: HTMLElement): void {
  element.scrollTop = element.scrollHeight;
}

/**
 * Keeps a scrolling list on its newest line while the reader is at the
 * bottom. The list also changes height when the panels above it grow or
 * shrink, which moves the bottom without adding a line, so a resize of the
 * list or of its content scrolls it back down. A reader who scrolls up to
 * read older lines stays where they are until they scroll back to the bottom.
 */
export function useStickToBottom<T extends HTMLElement>(change: unknown): {
  ref: RefObject<T | null>;
  onScroll: () => void;
} {
  const ref = useRef<T | null>(null);
  const atBottom = useRef(true);

  const lastScrollTop = useRef(0);

  // Only a move up lets go of the bottom. A list that gets shorter or longer
  // moves the bottom away without the reader scrolling, and that must not
  // count as reading older lines.
  const onScroll = useCallback(() => {
    const element = ref.current;
    if (!element) return;
    const distance = element.scrollHeight - element.scrollTop - element.clientHeight;
    if (distance <= STICK_TO_BOTTOM_SLACK_PX) atBottom.current = true;
    else if (element.scrollTop < lastScrollTop.current) atBottom.current = false;
    lastScrollTop.current = element.scrollTop;
  }, []);

  useLayoutEffect(() => {
    const element = ref.current;
    if (element && atBottom.current) scrollToBottom(element);
  }, [change]);

  useEffect(() => {
    const element = ref.current;
    if (!element || typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver(() => {
      if (atBottom.current) scrollToBottom(element);
    });
    observer.observe(element);
    for (const child of Array.from(element.children)) observer.observe(child);
    return () => observer.disconnect();
  }, []);

  return { ref, onScroll };
}
