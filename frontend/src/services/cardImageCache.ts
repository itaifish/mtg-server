import type { MtgApiClient } from '@/api/client';
import { createRequestQueue, exclusiveRunner } from './requestQueue';

export const CARD_IMAGE_LIMITS = {
  /**
   * Scryfall allows 2 requests a second to /cards/named, the endpoint of the
   * server's image URLs. The extra 100 ms keeps two requests from reaching
   * Scryfall less than 500 ms apart when the network delays the first one.
   * https://scryfall.com/docs/api/rate-limits
   */
  scryfallIntervalMs: 600,
  /** Scryfall refuses every request for 30 seconds after a 429 response. */
  rateLimitedPauseMs: 30_000,
  /** Each retry after a failure that is not a rate limit waits this much longer than the one before. */
  retryBackoffMs: 1_000,
  attempts: 4,
} as const;

const SCRYFALL_API_HOST = 'api.scryfall.com';
const SCRYFALL_LOCK_NAME = 'scryfall-api';
const IMAGE_VERSION = 'normal';
const HTTP_TOO_MANY_REQUESTS = 429;
const HTTP_NOT_FOUND = 404;
const MS_PER_SECOND = 1_000;

type FailureKind = 'rateLimited' | 'missing' | 'transient';

/** A failed image download, with what it says about trying again. */
class ImageFetchError extends Error {
  constructor(
    readonly kind: FailureKind,
    message: string,
    readonly retryAfterMs?: number,
  ) {
    super(message);
  }
}

const FAILURE_BY_STATUS: Partial<Record<number, FailureKind>> = {
  [HTTP_TOO_MANY_REQUESTS]: 'rateLimited',
  [HTTP_NOT_FOUND]: 'missing',
};

const scryfallQueue = createRequestQueue(
  CARD_IMAGE_LIMITS.scryfallIntervalMs,
  exclusiveRunner(SCRYFALL_LOCK_NAME),
);

/** Object URLs of downloaded images by oracle id. `null` marks a card Scryfall has no image for. */
const images = new Map<string, string | null>();
/** Lookups that have not settled, so the copies of a card share one download. */
const pending = new Map<string, Promise<string | null>>();

/** The Retry-After header in milliseconds. A browser can read it only from a same-origin response. */
function retryAfterMs(res: Response): number | undefined {
  const seconds = Number(res.headers.get('Retry-After'));
  return seconds > 0 ? seconds * MS_PER_SECOND : undefined;
}

async function fetchScryfall(client: MtgApiClient, url: string): Promise<Response> {
  try {
    return await scryfallQueue.schedule(() => client.fetchRaw(url));
  } catch {
    // Scryfall's 429 response has no Access-Control-Allow-Origin header, so a
    // browser reports it as a network error and the status is never seen.
    throw new ImageFetchError('rateLimited', 'Image fetch failed: no response from Scryfall');
  }
}

async function download(client: MtgApiClient, url: string): Promise<string> {
  const res = new URL(url).host === SCRYFALL_API_HOST
    ? await fetchScryfall(client, url)
    : await client.fetchRaw(url);
  if (!res.ok) {
    const kind = FAILURE_BY_STATUS[res.status] ?? 'transient';
    throw new ImageFetchError(kind, `Image fetch failed: ${res.status}`, retryAfterMs(res));
  }
  return URL.createObjectURL(await res.blob());
}

function delay(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

async function lookUp(client: MtgApiClient, oracleId: string): Promise<string | null> {
  for (let attempt = 1; ; attempt++) {
    try {
      const { imageUrl } = await client.getCardImage(oracleId, IMAGE_VERSION);
      return await download(client, imageUrl);
    } catch (error) {
      const failure = error instanceof ImageFetchError ? error : undefined;
      const kind = failure?.kind ?? 'transient';
      if (kind === 'missing') return null;
      if (attempt >= CARD_IMAGE_LIMITS.attempts) throw error;
      if (kind === 'rateLimited') {
        scryfallQueue.pauseFor(failure?.retryAfterMs ?? CARD_IMAGE_LIMITS.rateLimitedPauseMs);
      } else {
        await delay(CARD_IMAGE_LIMITS.retryBackoffMs * attempt);
      }
    }
  }
}

/** The image an earlier lookup downloaded: `undefined` when there is none yet, `null` when Scryfall has none. */
export function cachedCardImageUrl(oracleId: string): string | null | undefined {
  return images.get(oracleId);
}

/**
 * The object URL of a card's image, downloaded from the server's image URL
 * and kept while the page is open. Resolves to `null` when Scryfall has no
 * image of the card. Rejects when every attempt failed, and the next call
 * tries again.
 */
export function getCardImageUrl(client: MtgApiClient, oracleId: string): Promise<string | null> {
  const cached = images.get(oracleId);
  if (cached !== undefined) return Promise.resolve(cached);
  const inFlight = pending.get(oracleId);
  if (inFlight) return inFlight;

  const lookup = lookUp(client, oracleId)
    .then((url) => {
      images.set(oracleId, url);
      return url;
    })
    .finally(() => pending.delete(oracleId));
  pending.set(oracleId, lookup);
  return lookup;
}
