import type { BrowserContext, Route } from '@playwright/test';

/**
 * Scryfall's published limits for /cards/named: 2 requests a second, and 30
 * seconds of refused requests after a client goes over.
 * https://scryfall.com/docs/api/rate-limits
 */
export const SCRYFALL_LIMITS = {
  requestsPerWindow: 2,
  windowMs: 1_000,
  lockoutMs: 30_000,
} as const;

const NAMED_CARD_ROUTE = 'https://api.scryfall.com/cards/named**';
const NAME_PARAM = 'exact';
/** A 1 by 1 pixel PNG, so an image that loads has a width. */
const PIXEL_PNG = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8DwHwAFBQIAX8jx0gAAAABJRU5ErkJggg==',
  'base64',
);

export interface FakeScryfall {
  /** The card names of the requests Scryfall answered, in order. */
  served: string[];
  /** The card names of the requests Scryfall refused for going over its limit. */
  refused: string[];
}

/**
 * Answers the Scryfall image requests of one browser context, as one client
 * address, with a blank image, and refuses them the way Scryfall does when the
 * page goes over the limit. Scryfall's 429 response carries no CORS header, so
 * the page sees a refused request as a network error, and so does this fake.
 */
export async function fakeScryfall(context: BrowserContext): Promise<FakeScryfall> {
  const fake: FakeScryfall = { served: [], refused: [] };
  const recentStarts: number[] = [];
  let lockedUntil = 0;

  await context.route(NAMED_CARD_ROUTE, async (route: Route) => {
    const now = Date.now();
    const name = new URL(route.request().url()).searchParams.get(NAME_PARAM) ?? '';
    while (recentStarts.length > 0 && recentStarts[0] <= now - SCRYFALL_LIMITS.windowMs) recentStarts.shift();
    recentStarts.push(now);
    if (recentStarts.length > SCRYFALL_LIMITS.requestsPerWindow) {
      lockedUntil = Math.max(lockedUntil, now + SCRYFALL_LIMITS.lockoutMs);
    }
    if (now < lockedUntil) {
      fake.refused.push(name);
      await route.abort('failed');
      return;
    }
    fake.served.push(name);
    await route.fulfill({
      status: 200,
      contentType: 'image/png',
      headers: { 'Access-Control-Allow-Origin': '*' },
      body: PIXEL_PNG,
    });
  });
  return fake;
}
