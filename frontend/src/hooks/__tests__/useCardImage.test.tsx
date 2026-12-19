import { beforeEach, describe, expect, it, vi } from 'vitest';
import { act, renderHook } from '@testing-library/react';
import type { ReactNode } from 'react';
import { ApiClientContext } from '@/api/apiClientContext';
import type { MtgApiClient } from '@/api/client';
import { cachedCardImageUrl, getCardImageUrl } from '@/services/cardImageCache';
import { useCardImage } from '../useCardImage';

vi.mock('@/services/cardImageCache', () => ({ cachedCardImageUrl: vi.fn(), getCardImageUrl: vi.fn() }));

const lookup = vi.mocked(getCardImageUrl);
const cached = vi.mocked(cachedCardImageUrl);
const client = {} as MtgApiClient;
const ORACLE_ID = 'oracle-1';
const OTHER_ORACLE_ID = 'oracle-2';
const IMAGE_URL = 'https://example.test/card.jpg';

function wrapper({ children }: { children: ReactNode }) {
  return <ApiClientContext.Provider value={client}>{children}</ApiClientContext.Provider>;
}

/** A cache that the mocked lookup fills, the way the real one does. */
function fillCacheOnLookup(urls: Map<string, string | null>, result: () => Promise<string | null>) {
  cached.mockImplementation((oracleId) => urls.get(oracleId));
  lookup.mockImplementation(async (_client, oracleId) => {
    const url = await result();
    urls.set(oracleId, url);
    return url;
  });
}

/** Lets the lookup promise settle and the hook react to it. */
async function settle() {
  await act(async () => {
    await Promise.resolve();
  });
}

describe('useCardImage', () => {
  beforeEach(() => {
    lookup.mockReset();
    cached.mockReset();
  });

  it('returns the image URL the lookup finds', async () => {
    fillCacheOnLookup(new Map(), () => Promise.resolve(IMAGE_URL));
    const { result } = renderHook(() => useCardImage(ORACLE_ID), { wrapper });
    expect(result.current).toBeNull();
    await settle();
    expect(result.current).toBe(IMAGE_URL);
  });

  it('shows a cached image on the first render and looks nothing up', () => {
    cached.mockReturnValue(IMAGE_URL);
    const { result } = renderHook(() => useCardImage(ORACLE_ID), { wrapper });
    expect(result.current).toBe(IMAGE_URL);
    expect(lookup).not.toHaveBeenCalled();
  });

  it('shows no image of the previous card while the next one loads', async () => {
    const urls = new Map<string, string | null>([[ORACLE_ID, IMAGE_URL]]);
    fillCacheOnLookup(urls, () => new Promise(() => undefined));
    const { result, rerender } = renderHook(({ oracleId }) => useCardImage(oracleId), {
      wrapper,
      initialProps: { oracleId: ORACLE_ID },
    });
    rerender({ oracleId: OTHER_ORACLE_ID });
    expect(result.current).toBeNull();
  });

  it('shows no image after a failed lookup, and a later mount looks it up again', async () => {
    fillCacheOnLookup(new Map(), () => Promise.reject(new Error('offline')));
    const first = renderHook(() => useCardImage(ORACLE_ID), { wrapper });
    await settle();
    expect(first.result.current).toBeNull();
    first.unmount();
    renderHook(() => useCardImage(ORACLE_ID), { wrapper });
    expect(lookup).toHaveBeenCalledTimes(2);
  });
});
