import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { MtgApiClient } from '@/api/client';

type CardImageCache = typeof import('../cardImageCache');

const SCRYFALL_URL = 'https://api.scryfall.com/cards/named?exact=';
const OBJECT_URL = 'blob:card';
const HTTP = { ok: 200, notFound: 404, serverError: 500 } as const;

function fakeClient(respond: () => Promise<Response>) {
  const fetchTimes: number[] = [];
  const fetchRaw = vi.fn(() => {
    fetchTimes.push(Date.now());
    return respond();
  });
  const getCardImage = vi.fn((oracleId: string) => Promise.resolve({ imageUrl: `${SCRYFALL_URL}${oracleId}` }));
  const client = { fetchRaw, getCardImage } as unknown as MtgApiClient;
  return { client, fetchRaw, fetchTimes };
}

function respondWith(status: number) {
  return () => Promise.resolve(new Response(status === HTTP.ok ? 'image' : null, { status }));
}

describe('getCardImageUrl', () => {
  let cache: CardImageCache;

  beforeEach(async () => {
    vi.useFakeTimers();
    vi.stubGlobal('URL', Object.assign(URL, { createObjectURL: () => OBJECT_URL }));
    // The cache and the rate limit are module state, so each test loads a fresh module.
    vi.resetModules();
    cache = await import('../cardImageCache');
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it('downloads the image once for every copy of a card', async () => {
    const { client, fetchRaw } = fakeClient(respondWith(HTTP.ok));
    const lookups = [1, 2, 3].map(() => cache.getCardImageUrl(client, 'bolt'));
    await vi.advanceTimersByTimeAsync(cache.CARD_IMAGE_LIMITS.scryfallIntervalMs);
    expect(await Promise.all(lookups)).toEqual([OBJECT_URL, OBJECT_URL, OBJECT_URL]);
    expect(fetchRaw).toHaveBeenCalledOnce();
    expect(cache.cachedCardImageUrl('bolt')).toBe(OBJECT_URL);
  });

  it('starts Scryfall downloads no closer together than its rate limit allows', async () => {
    const { client, fetchTimes } = fakeClient(respondWith(HTTP.ok));
    const begin = Date.now();
    const cards = ['bolt', 'plains', 'riddler', 'denial'];
    const lookups = cards.map((card) => cache.getCardImageUrl(client, card));
    await vi.advanceTimersByTimeAsync(cache.CARD_IMAGE_LIMITS.scryfallIntervalMs * cards.length);
    await Promise.all(lookups);
    expect(fetchTimes.map((time) => time - begin)).toEqual(
      cards.map((_, index) => index * cache.CARD_IMAGE_LIMITS.scryfallIntervalMs),
    );
  });

  it('pauses every Scryfall download after a refused request, then retries', async () => {
    const respond = vi.fn<() => Promise<Response>>()
      .mockRejectedValueOnce(new TypeError('Failed to fetch'))
      .mockImplementation(respondWith(HTTP.ok));
    const { client, fetchRaw } = fakeClient(respond);
    const lookup = cache.getCardImageUrl(client, 'bolt');
    await vi.advanceTimersByTimeAsync(cache.CARD_IMAGE_LIMITS.rateLimitedPauseMs - 1);
    expect(fetchRaw).toHaveBeenCalledOnce();
    await vi.advanceTimersByTimeAsync(1);
    expect(await lookup).toBe(OBJECT_URL);
    expect(fetchRaw).toHaveBeenCalledTimes(2);
  });

  it('remembers a card Scryfall has no image for and never asks again', async () => {
    const { client, fetchRaw } = fakeClient(respondWith(HTTP.notFound));
    const lookup = cache.getCardImageUrl(client, 'token');
    await vi.advanceTimersByTimeAsync(0);
    expect(await lookup).toBeNull();
    expect(await cache.getCardImageUrl(client, 'token')).toBeNull();
    expect(fetchRaw).toHaveBeenCalledOnce();
    expect(cache.cachedCardImageUrl('token')).toBeNull();
  });

  it('retries a server error with a longer wait each time, and a later lookup tries again', async () => {
    const { client, fetchRaw } = fakeClient(respondWith(HTTP.serverError));
    const { attempts, retryBackoffMs } = cache.CARD_IMAGE_LIMITS;
    const lookup = cache.getCardImageUrl(client, 'bolt');
    const failure = expect(lookup).rejects.toThrow(`Image fetch failed: ${HTTP.serverError}`);
    const allBackoffMs = retryBackoffMs * (attempts * (attempts - 1)) / 2;
    await vi.advanceTimersByTimeAsync(allBackoffMs + cache.CARD_IMAGE_LIMITS.scryfallIntervalMs * attempts);
    await failure;
    expect(fetchRaw).toHaveBeenCalledTimes(attempts);

    fetchRaw.mockImplementation(respondWith(HTTP.ok));
    const retry = cache.getCardImageUrl(client, 'bolt');
    await vi.advanceTimersByTimeAsync(cache.CARD_IMAGE_LIMITS.scryfallIntervalMs);
    expect(await retry).toBe(OBJECT_URL);
  });
});
