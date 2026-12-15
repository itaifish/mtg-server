import { describe, it, expect, vi, beforeEach } from 'vitest';
import { ApiError, MtgApiClient, PLAYER_TOKEN_HEADER } from '../client';
import { forgetAllPlayerTokens, playerTokenFor, rememberPlayerToken } from '../playerTokens';

const BASE_URL = 'http://localhost:13734';
const DECKLIST = [{ cardName: 'Forest', count: 17 }];

function mockFetchOk(body: unknown) {
  return vi.spyOn(globalThis, 'fetch').mockResolvedValue({
    ok: true,
    json: () => Promise.resolve(body),
  } as Response);
}

function mockFetchErr(status: number) {
  return vi.spyOn(globalThis, 'fetch').mockResolvedValue({
    ok: false,
    status,
    statusText: 'Error',
    json: () => Promise.resolve({ message: 'rejected' }),
  } as Response);
}

function sentHeaders(spy: ReturnType<typeof mockFetchOk>, call = 0): Record<string, string> {
  return spy.mock.calls[call][1]?.headers as Record<string, string>;
}

describe('MtgApiClient player tokens', () => {
  let client: MtgApiClient;

  beforeEach(() => {
    vi.restoreAllMocks();
    forgetAllPlayerTokens();
    client = new MtgApiClient({ baseUrl: BASE_URL, apiKey: 'api-key' });
  });

  it('remembers the token that createGame returns', async () => {
    mockFetchOk({ gameId: 'g1', playerId: 'p1', playerToken: 'p1-token' });

    await client.createGame({ format: 'STANDARD', gameName: 'Game', playerName: 'Alice', decklist: DECKLIST });

    expect(playerTokenFor('g1', 'p1')).toBe('p1-token');
  });

  it('remembers the token that joinGame returns', async () => {
    mockFetchOk({ playerId: 'p2', playerToken: 'p2-token' });

    await client.joinGame({ gameId: 'g1', playerName: 'Bob', decklist: DECKLIST });

    expect(playerTokenFor('g1', 'p2')).toBe('p2-token');
  });

  it('sends no token with createGame, joinGame, listGames or ping', async () => {
    const spy = mockFetchOk({ gameId: 'g1', playerId: 'p1', playerToken: 'p1-token', games: [] });

    await client.createGame({ format: 'STANDARD', gameName: 'Game', playerName: 'Alice', decklist: DECKLIST });
    await client.joinGame({ gameId: 'g1', playerName: 'Bob', decklist: DECKLIST });
    await client.listGames();
    await client.ping();

    for (let call = 0; call < spy.mock.calls.length; call++) {
      expect(sentHeaders(spy, call)).not.toHaveProperty(PLAYER_TOKEN_HEADER);
    }
  });

  describe('with a remembered token', () => {
    beforeEach(() => {
      rememberPlayerToken('g1', 'p1', 'p1-token');
      rememberPlayerToken('g1', 'p2', 'p2-token');
    });

    it('sends the token of the viewing player with getGameState', async () => {
      const spy = mockFetchOk({});

      await client.getGameState({ gameId: 'g1', playerId: 'p2' });

      expect(sentHeaders(spy)[PLAYER_TOKEN_HEADER]).toBe('p2-token');
      expect(sentHeaders(spy)['x-api-key']).toBe('api-key');
    });

    it('sends the token of the acting player with every player request', async () => {
      const spy = mockFetchOk({});

      await client.submitAction({ gameId: 'g1', playerId: 'p1', action: { passPriority: {} } });
      await client.getLegalActions({ gameId: 'g1', playerId: 'p1' });
      await client.setReady({ gameId: 'g1', playerId: 'p1', ready: true });
      await client.leaveGame({ gameId: 'g1', playerId: 'p1' });

      expect(spy).toHaveBeenCalledTimes(4);
      for (let call = 0; call < 4; call++) {
        expect(sentHeaders(spy, call)[PLAYER_TOKEN_HEADER]).toBe('p1-token');
      }
    });

    it('never puts the token in the URL or the body', async () => {
      const spy = mockFetchOk({});

      await client.submitAction({ gameId: 'g1', playerId: 'p1', action: { passPriority: {} } });
      await client.getLegalActions({ gameId: 'g1', playerId: 'p1' });

      for (const [url, init] of spy.mock.calls) {
        expect(String(url)).not.toContain('p1-token');
        expect(String(init?.body ?? '')).not.toContain('p1-token');
      }
    });

    it('forgets the token after the player leaves the game', async () => {
      mockFetchOk({ gameId: 'g1', playersRemaining: 1 });

      await client.leaveGame({ gameId: 'g1', playerId: 'p1' });

      expect(playerTokenFor('g1', 'p1')).toBeUndefined();
      expect(playerTokenFor('g1', 'p2')).toBe('p2-token');
    });

    it('keeps the token when the server rejects leaveGame', async () => {
      mockFetchErr(400);

      await expect(client.leaveGame({ gameId: 'g1', playerId: 'p1' })).rejects.toThrow(ApiError);

      expect(playerTokenFor('g1', 'p1')).toBe('p1-token');
    });
  });

  describe('without a remembered token', () => {
    it('requests the public view from getGameState', async () => {
      const spy = mockFetchOk({});

      await client.getGameState({ gameId: 'g1', playerId: 'p1' });
      await client.getGameState({ gameId: 'g1' });

      expect(sentHeaders(spy, 0)).not.toHaveProperty(PLAYER_TOKEN_HEADER);
      expect(sentHeaders(spy, 1)).not.toHaveProperty(PLAYER_TOKEN_HEADER);
    });

    it('does not use a token from another game', async () => {
      rememberPlayerToken('g2', 'p1', 'other-game-token');
      const spy = mockFetchOk({});

      await client.getGameState({ gameId: 'g1', playerId: 'p1' });

      expect(sentHeaders(spy)).not.toHaveProperty(PLAYER_TOKEN_HEADER);
    });

    it('rejects player requests before they reach the server', async () => {
      const spy = mockFetchOk({});

      const requests = [
        client.submitAction({ gameId: 'g1', playerId: 'p1', action: { passPriority: {} } }),
        client.getLegalActions({ gameId: 'g1', playerId: 'p1' }),
        client.setReady({ gameId: 'g1', playerId: 'p1', ready: true }),
        client.leaveGame({ gameId: 'g1', playerId: 'p1' }),
      ];

      for (const request of requests) {
        await expect(request).rejects.toMatchObject({ status: 401, errorType: 'UnauthorizedError' });
      }
      expect(spy).not.toHaveBeenCalled();
    });
  });

  it('classifies 401 as UnauthorizedError', async () => {
    rememberPlayerToken('g1', 'p1', 'stale-token');
    mockFetchErr(401);

    await expect(client.getLegalActions({ gameId: 'g1', playerId: 'p1' })).rejects.toMatchObject({
      status: 401,
      errorType: 'UnauthorizedError',
      message: 'rejected',
    });
  });
});
