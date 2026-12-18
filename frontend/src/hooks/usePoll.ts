import { useEffect } from 'react';

/**
 * Runs `load` at once and then every `intervalMs`. Pass `null` to stop. A
 * tick is skipped while the previous load is still waiting, so a slow server
 * does not collect a queue of requests. A new `load` starts a new poll, so
 * wrap it in `useCallback`.
 */
export function usePoll(load: (() => Promise<unknown>) | null, intervalMs: number): void {
  useEffect(() => {
    if (!load) return;
    let inFlight = false;
    const poll = async () => {
      if (inFlight) return;
      inFlight = true;
      try {
        await load();
      } catch {
        // A failed load is retried on the next tick.
      } finally {
        inFlight = false;
      }
    };
    void poll();
    const id = window.setInterval(() => void poll(), intervalMs);
    return () => window.clearInterval(id);
  }, [load, intervalMs]);
}
