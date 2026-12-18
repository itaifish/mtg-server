import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, renderHook } from '@testing-library/react';
import { usePoll } from '../usePoll';

const INTERVAL_MS = 100;
const TICKS = 3;

describe('usePoll', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it('loads at once and then on every tick', async () => {
    const load = vi.fn().mockResolvedValue(undefined);
    renderHook(() => usePoll(load, INTERVAL_MS));
    for (let tick = 0; tick < TICKS; tick++) {
      await act(() => vi.advanceTimersByTimeAsync(INTERVAL_MS));
    }
    expect(load).toHaveBeenCalledTimes(1 + TICKS);
  });

  it('skips ticks while a load is still waiting', async () => {
    let finish: () => void = () => undefined;
    const load = vi.fn(
      () =>
        new Promise<void>((resolve) => {
          finish = resolve;
        }),
    );
    renderHook(() => usePoll(load, INTERVAL_MS));
    await act(() => vi.advanceTimersByTimeAsync(INTERVAL_MS * TICKS));
    expect(load).toHaveBeenCalledTimes(1);

    await act(async () => finish());
    await act(() => vi.advanceTimersByTimeAsync(INTERVAL_MS));
    expect(load).toHaveBeenCalledTimes(2);
  });

  it('keeps polling after a load fails', async () => {
    const load = vi.fn().mockRejectedValueOnce(new Error('offline')).mockResolvedValue(undefined);
    renderHook(() => usePoll(load, INTERVAL_MS));
    await act(() => vi.advanceTimersByTimeAsync(INTERVAL_MS));
    expect(load).toHaveBeenCalledTimes(2);
  });

  it('does nothing without a load and stops on unmount', async () => {
    const load = vi.fn().mockResolvedValue(undefined);
    const { rerender, unmount } = renderHook(
      ({ active }: { active: boolean }) => usePoll(active ? load : null, INTERVAL_MS),
      { initialProps: { active: false } },
    );
    await act(() => vi.advanceTimersByTimeAsync(INTERVAL_MS));
    expect(load).not.toHaveBeenCalled();

    rerender({ active: true });
    expect(load).toHaveBeenCalledTimes(1);
    unmount();
    await act(() => vi.advanceTimersByTimeAsync(INTERVAL_MS * TICKS));
    expect(load).toHaveBeenCalledTimes(1);
  });
});
