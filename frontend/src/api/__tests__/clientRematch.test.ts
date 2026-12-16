import { beforeEach, describe, expect, it, vi } from 'vitest';
import { LOBBY_TOKEN_HEADER, MtgApiClient, PLAYER_TOKEN_HEADER } from '../client';
import { forgetAllPlayerTokens, playerTokenFor, rememberPlayerToken } from '../playerTokens';

const BASE_URL = 'http://localhost:13734';

function ok(body: unknown) {
  return { ok: true, json: () => Promise.resolve(body) } as Response;
}

describe('MtgApiClient.offerRematch', () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    localStorage.clear();
    forgetAllPlayerTokens();
    rememberPlayerToken('finished', 'finished-player', 'finished-token');
    rememberPlayerToken('lobby', 'lobby-player', 'lobby-token');
  });

  it('sends the finished seat token and the offered lobby token', async () => {
    const fetchSpy = vi.spyOn(globalThis, 'fetch').mockResolvedValue(ok({ rematchGameId: 'lobby' }));
    const client = new MtgApiClient({ baseUrl: BASE_URL });

    await expect(client.offerRematch({
      gameId: 'finished',
      playerId: 'finished-player',
      rematchGameId: 'lobby',
      lobbyPlayerId: 'lobby-player',
    })).resolves.toEqual({ rematchGameId: 'lobby' });

    const [url, init] = fetchSpy.mock.calls[0];
    expect(url).toBe(`${BASE_URL}/games/finished/rematch`);
    expect(init?.headers).toMatchObject({
      [PLAYER_TOKEN_HEADER]: 'finished-token',
      [LOBBY_TOKEN_HEADER]: 'lobby-token',
    });
    expect(JSON.parse(String(init?.body))).toEqual({
      playerId: 'finished-player',
      rematchGameId: 'lobby',
    });
    expect(playerTokenFor('finished', 'finished-player')).toBe('finished-token');
  });

  it('reads the recorded lobby with the finished token and no lobby token', async () => {
    const fetchSpy = vi.spyOn(globalThis, 'fetch').mockResolvedValue(ok({}));
    const client = new MtgApiClient({ baseUrl: BASE_URL });

    await client.offerRematch({ gameId: 'finished', playerId: 'finished-player' });

    const [, init] = fetchSpy.mock.calls[0];
    expect(init?.headers).toMatchObject({ [PLAYER_TOKEN_HEADER]: 'finished-token' });
    expect(init?.headers).not.toHaveProperty(LOBBY_TOKEN_HEADER);
    expect(JSON.parse(String(init?.body))).toEqual({ playerId: 'finished-player' });
  });

  it('refuses to offer a lobby whose seat token this client does not hold', async () => {
    const fetchSpy = vi.spyOn(globalThis, 'fetch').mockResolvedValue(ok({}));
    const client = new MtgApiClient({ baseUrl: BASE_URL });

    await expect(client.offerRematch({
      gameId: 'finished',
      playerId: 'finished-player',
      rematchGameId: 'lobby',
      lobbyPlayerId: 'someone-else',
    })).rejects.toThrow('This client holds no player token for the game. Join the game again.');
    expect(fetchSpy).not.toHaveBeenCalled();
  });
});
