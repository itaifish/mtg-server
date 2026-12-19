/** Runs `hold` while no other caller of the same runner is inside it. */
export type ExclusiveRunner = (hold: () => Promise<void>) => Promise<void>;

/**
 * An exclusive runner that the tabs of this origin share when the browser has
 * the Web Locks API. Two tabs on one machine reach Scryfall from one address,
 * so they share its rate limit. Without the API, the runner covers this page.
 */
export function exclusiveRunner(lockName: string): ExclusiveRunner {
  const locks = globalThis.navigator?.locks;
  if (locks) return (hold) => locks.request(lockName, hold);
  let tail: Promise<void> = Promise.resolve();
  return (hold) => {
    const run = tail.then(hold);
    tail = run.catch(() => undefined);
    return run;
  };
}

/**
 * Starts tasks one at a time, each at least `intervalMs` after the one before
 * it started. `pauseFor` holds back every task that has not started yet.
 */
export interface RequestQueue {
  schedule<T>(task: () => Promise<T>): Promise<T>;
  pauseFor(ms: number): void;
}

function delay(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

export function createRequestQueue(intervalMs: number, runExclusive: ExclusiveRunner): RequestQueue {
  let pausedUntil = 0;

  const waitWhilePaused = async () => {
    // A pause can arrive during the wait, so the time is checked again after it.
    for (let wait = pausedUntil - Date.now(); wait > 0; wait = pausedUntil - Date.now()) {
      await delay(wait);
    }
  };

  return {
    schedule<T>(task: () => Promise<T>): Promise<T> {
      return new Promise<T>((resolve, reject) => {
        runExclusive(async () => {
          await waitWhilePaused();
          Promise.resolve().then(task).then(resolve, reject);
          await delay(intervalMs);
        }).catch(reject);
      });
    },
    pauseFor(ms: number) {
      pausedUntil = Math.max(pausedUntil, Date.now() + ms);
    },
  };
}
