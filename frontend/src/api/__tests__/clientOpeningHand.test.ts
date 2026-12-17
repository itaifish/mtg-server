import { beforeEach, describe, expect, it, vi } from 'vitest';
import { MtgApiClient } from '../client';
import { forgetAllPlayerTokens, rememberPlayerToken } from '../playerTokens';

describe('MtgApiClient opening hand actions', () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    forgetAllPlayerTokens();
    rememberPlayerToken('g1', 'p1', 'p1-token');
  });

  it('posts revealOpeningHand for the chosen card', async () => {
    const spy = vi.spyOn(globalThis, 'fetch').mockResolvedValue({
      ok: true,
      json: () => Promise.resolve({ gameId: 'g1', actionCount: 3, status: 'IN_PROGRESS' }),
    } as Response);
    const client = new MtgApiClient({ baseUrl: 'http://localhost:13734' });

    await client.revealOpeningHand('g1', 'p1', 42);

    expect(spy).toHaveBeenCalledWith(
      'http://localhost:13734/games/g1/actions',
      expect.objectContaining({ method: 'POST' }),
    );
    const body = JSON.parse(spy.mock.calls[0][1]?.body as string);
    expect(body).toMatchObject({ playerId: 'p1', action: { revealOpeningHand: { objectId: 42 } } });
  });
});
