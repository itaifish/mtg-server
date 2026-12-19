import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createRequestQueue, exclusiveRunner } from '../requestQueue';

const INTERVAL_MS = 600;
const PAUSE_MS = 30_000;
const LOCK_NAME = 'test-lock';
const TASKS = 3;

function startTimes() {
  const started: number[] = [];
  const task = () => {
    started.push(Date.now());
    return Promise.resolve(started.length);
  };
  return { started, task };
}

describe('createRequestQueue', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it('starts each task one interval after the one before', async () => {
    const queue = createRequestQueue(INTERVAL_MS, exclusiveRunner(LOCK_NAME));
    const { started, task } = startTimes();
    const begin = Date.now();
    const results = Array.from({ length: TASKS }, () => queue.schedule(task));
    await vi.advanceTimersByTimeAsync(INTERVAL_MS * TASKS);
    expect(await Promise.all(results)).toEqual([1, 2, 3]);
    expect(started.map((time) => time - begin)).toEqual([0, INTERVAL_MS, 2 * INTERVAL_MS]);
  });

  it('holds back tasks that have not started during a pause', async () => {
    const queue = createRequestQueue(INTERVAL_MS, exclusiveRunner(LOCK_NAME));
    const { started, task } = startTimes();
    const begin = Date.now();
    void queue.schedule(task);
    await vi.advanceTimersByTimeAsync(0);
    queue.pauseFor(PAUSE_MS);
    void queue.schedule(task);
    await vi.advanceTimersByTimeAsync(PAUSE_MS - 1);
    expect(started).toHaveLength(1);
    await vi.advanceTimersByTimeAsync(1);
    expect(started.map((time) => time - begin)).toEqual([0, PAUSE_MS]);
  });

  it('passes a failed task to its caller and runs the next one', async () => {
    const queue = createRequestQueue(INTERVAL_MS, exclusiveRunner(LOCK_NAME));
    const failed = queue.schedule(() => Promise.reject(new Error('offline')));
    const next = queue.schedule(() => Promise.resolve('ok'));
    const failure = expect(failed).rejects.toThrow('offline');
    await vi.advanceTimersByTimeAsync(INTERVAL_MS * 2);
    await failure;
    expect(await next).toBe('ok');
  });
});

describe('exclusiveRunner', () => {
  afterEach(() => vi.unstubAllGlobals());

  it('takes the Web Lock of its name when the browser has the Web Locks API', async () => {
    const request = vi.fn((_name: string, hold: () => Promise<void>) => hold());
    vi.stubGlobal('navigator', { locks: { request } });
    const hold = vi.fn(() => Promise.resolve());
    await exclusiveRunner(LOCK_NAME)(hold);
    expect(request).toHaveBeenCalledWith(LOCK_NAME, hold);
    expect(hold).toHaveBeenCalledOnce();
  });
});
