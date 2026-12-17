import { useEffect, useState } from 'react';

/** WCAG 4.1.3: how long a status line must stay the same before a screen reader hears it. */
export const ANNOUNCE_SETTLE_MS = 600;

/**
 * WCAG 4.1.3: the value once it has stayed the same for `delayMs`. Until then it returns
 * the last value that did. A status line that flips several times in a
 * second, as it does while the game passes priority for the player, reaches a
 * live region once instead of once per flip.
 */
export function useSettledValue<T>(value: T, delayMs: number = ANNOUNCE_SETTLE_MS): T {
  const [settled, setSettled] = useState(value);

  useEffect(() => {
    const timer = window.setTimeout(() => setSettled(value), delayMs);
    return () => window.clearTimeout(timer);
  }, [value, delayMs]);

  return settled;
}
