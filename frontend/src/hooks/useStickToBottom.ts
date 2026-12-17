import { useCallback, useEffect, useLayoutEffect, useRef } from 'react';
import type { RefObject } from 'react';

/** How close to the bottom, in pixels, still counts as reading the newest line. */
export const STICK_TO_BOTTOM_SLACK_PX = 24;

interface ScrollLayout {
  scrollTop: number;
  scrollHeight: number;
  clientHeight: number;
}

function layoutOf({ scrollTop, scrollHeight, clientHeight }: HTMLElement): ScrollLayout {
  return { scrollTop, scrollHeight, clientHeight };
}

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
  const observer = useRef<ResizeObserver | null>(null);
  const last = useRef<ScrollLayout>({ scrollTop: 0, scrollHeight: 0, clientHeight: 0 });

  // Only the reader moving up lets go of the bottom. When the list or its
  // lines change size, as on a window resize, the browser moves scrollTop
  // by itself, and that must not count as reading older lines.
  const onScroll = useCallback(() => {
    const element = ref.current;
    if (!element) return;
    const { scrollTop, scrollHeight, clientHeight } = element;
    const distance = scrollHeight - scrollTop - clientHeight;
    const sameLayout = scrollHeight === last.current.scrollHeight && clientHeight === last.current.clientHeight;
    if (distance <= STICK_TO_BOTTOM_SLACK_PX) atBottom.current = true;
    else if (sameLayout && scrollTop < last.current.scrollTop) atBottom.current = false;
    last.current = layoutOf(element);
  }, []);

  useLayoutEffect(() => {
    const element = ref.current;
    if (!element) return;
    for (const child of Array.from(element.children)) observer.current?.observe(child);
    if (atBottom.current) scrollToBottom(element);
    last.current = layoutOf(element);
  }, [change]);

  useEffect(() => {
    const element = ref.current;
    if (!element || typeof ResizeObserver === 'undefined') return;
    const resizes = new ResizeObserver(() => {
      if (atBottom.current) scrollToBottom(element);
      last.current = layoutOf(element);
    });
    observer.current = resizes;
    resizes.observe(element);
    for (const child of Array.from(element.children)) resizes.observe(child);
    return () => {
      resizes.disconnect();
      observer.current = null;
    };
  }, []);

  return { ref, onScroll };
}
