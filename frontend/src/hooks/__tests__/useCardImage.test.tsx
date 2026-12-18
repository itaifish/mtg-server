import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, renderHook } from '@testing-library/react';
import type { ReactNode } from 'react';
import { ApiClientContext } from '@/api/apiClientContext';
import type { MtgApiClient } from '@/api/client';
import { getCardImageUrl } from '@/services/cardImageCache';
import { MAX_RETRIES, RETRY_DELAY_MS, useCardImage } from '../useCardImage';

vi.mock('@/services/cardImageCache', () => ({ getCardImageUrl: vi.fn() }));

const lookup = vi.mocked(getCardImageUrl);
const client = {} as MtgApiClient;
const ORACLE_ID = 'oracle-1';
const IMAGE_URL = 'https://example.test/card.jpg';
/** Long enough for every retry the hook would schedule. */
const ALL_RETRIES_MS = RETRY_DELAY_MS * MAX_RETRIES * MAX_RETRIES;

function wrapper({ children }: { children: ReactNode }) {
  return <ApiClientContext.Provider value={client}>{children}</ApiClientContext.Provider>;
}

/** Lets the lookup promise settle and the hook react to it. */
async function settle() {
  await act(async () => {
    await Promise.resolve();
  });
}

describe('useCardImage', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    lookup.mockReset();
  });
  afterEach(() => vi.useRealTimers());

  it('returns the image URL the lookup finds', async () => {
    lookup.mockResolvedValue(IMAGE_URL);
    const { result } = renderHook(() => useCardImage(ORACLE_ID), { wrapper });
    await settle();
    expect(result.current).toBe(IMAGE_URL);
  });

  it('retries a miss up to the retry limit', async () => {
    lookup.mockResolvedValue(null);
    renderHook(() => useCardImage(ORACLE_ID), { wrapper });
    await settle();
    for (let retry = 1; retry <= MAX_RETRIES; retry++) {
      await act(async () => vi.advanceTimersByTime(RETRY_DELAY_MS * retry));
      await settle();
    }
    await act(async () => vi.advanceTimersByTime(ALL_RETRIES_MS));
    expect(lookup).toHaveBeenCalledTimes(1 + MAX_RETRIES);
  });

  it('sends no retry after it unmounts', async () => {
    lookup.mockResolvedValue(null);
    const { unmount } = renderHook(() => useCardImage(ORACLE_ID), { wrapper });
    await settle();
    unmount();
    await act(async () => vi.advanceTimersByTime(ALL_RETRIES_MS));
    expect(lookup).toHaveBeenCalledTimes(1);
  });

  it('treats a failed lookup as a miss and retries it', async () => {
    lookup.mockRejectedValueOnce(new Error('offline')).mockResolvedValue(IMAGE_URL);
    const { result } = renderHook(() => useCardImage(ORACLE_ID), { wrapper });
    await settle();
    await act(async () => vi.advanceTimersByTime(RETRY_DELAY_MS));
    await settle();
    expect(lookup).toHaveBeenCalledTimes(2);
    expect(result.current).toBe(IMAGE_URL);
  });
});
