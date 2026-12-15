import { beforeEach, describe, expect, it, vi } from 'vitest';
import { MtgApiClient } from '../client';
import { forgetAllPlayerTokens, rememberPlayerToken } from '../playerTokens';

function mockFetchOk(body: unknown) {
  return vi.spyOn(globalThis, 'fetch').mockResolvedValue({
    ok: true,
    json: () => Promise.resolve(body),
  } as Response);
}

describe('MtgApiClient card data', () => {
  let client: MtgApiClient;

  beforeEach(() => {
    vi.restoreAllMocks();
    forgetAllPlayerTokens();
    rememberPlayerToken('g1', 'p1', 'p1-token');
    client = new MtgApiClient({ baseUrl: 'http://localhost:13734/' });
  });

  it('gets a card by exact name without a player token', async () => {
    const spy = mockFetchOk({ card: { name: 'Ajani, Nacatl Pariah', faces: [] } });

    await client.getCard('Ajani, Nacatl Pariah');

    const [url, init] = spy.mock.calls[0];
    expect(url).toBe(
      'http://localhost:13734/cards/lookup?name=Ajani%2C+Nacatl+Pariah',
    );
    expect(init?.headers).not.toHaveProperty('x-mtg-player-token');
  });

  it('lists implemented cards with pagination and no player token', async () => {
    const spy = mockFetchOk({ cards: [], totalCount: 0 });

    await client.listImplementedCards({ limit: 25, offset: 50 });

    const [url, init] = spy.mock.calls[0];
    expect(url).toBe('http://localhost:13734/cards?limit=25&offset=50');
    expect(init?.headers).not.toHaveProperty('x-mtg-player-token');
  });
});