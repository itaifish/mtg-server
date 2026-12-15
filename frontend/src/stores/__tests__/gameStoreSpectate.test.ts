import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { MtgApiClient, PLAYER_TOKEN_HEADER } from '../../api/client';
import { forgetAllPlayerTokens, rememberPlayerToken } from '../../api/playerTokens';
import { GAME_POLL_INTERVAL_MS, useGameStore } from '../gameStore';
import { GameStatus } from '../../types/enums';
import type { GetGameStateResponse } from '../../types/api';

const BASE_URL = 'http://localhost:13734';

function state(actionCount: number, status: GameStatus = GameStatus.IN_PROGRESS): GetGameStateResponse {
  return { gameId: 'g1', status, players: [], turnNumber: 1, actionCount };
}

async function flush(): Promise<void> {
  await vi.advanceTimersByTimeAsync(0);
}

describe('gameStore spectating', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    useGameStore.getState().reset();
    forgetAllPlayerTokens();
  });

  afterEach(() => {
    useGameStore.getState().reset();
    vi.restoreAllMocks();
    vi.useRealTimers();
  });

  it('fetches at once and then at the poll cadence, with no player', async () => {
    const getGameState = vi.fn().mockResolvedValue(state(1));
    const client = { getGameState } as unknown as MtgApiClient;

    useGameStore.getState().startSpectating(client, 'g1');
    await flush();
    expect(getGameState).toHaveBeenCalledTimes(1);
    expect(getGameState).toHaveBeenCalledWith({ gameId: 'g1', playerId: undefined });

    await vi.advanceTimersByTimeAsync(GAME_POLL_INTERVAL_MS);
    expect(getGameState).toHaveBeenCalledTimes(2);
    expect(useGameStore.getState().legalActions).toEqual([]);
  });

  it('stops polling once the game has finished', async () => {
    const getGameState = vi.fn().mockResolvedValue(state(9, GameStatus.FINISHED));
    const client = { getGameState } as unknown as MtgApiClient;

    useGameStore.getState().startSpectating(client, 'g1');
    await flush();
    await vi.advanceTimersByTimeAsync(GAME_POLL_INTERVAL_MS * 3);

    expect(getGameState).toHaveBeenCalledTimes(1);
    expect(useGameStore.getState().pollingInterval).toBeNull();
  });

  it('never sends a player token, even when this browser holds one for the game', async () => {
    rememberPlayerToken('g1', 'p1', 'p1-secret');
    const fetchSpy = vi.spyOn(globalThis, 'fetch').mockResolvedValue({
      ok: true,
      json: () => Promise.resolve(state(1)),
    } as Response);

    useGameStore.getState().startSpectating(new MtgApiClient({ baseUrl: BASE_URL }), 'g1');
    await flush();
    await vi.advanceTimersByTimeAsync(GAME_POLL_INTERVAL_MS);

    expect(fetchSpy.mock.calls.length).toBeGreaterThanOrEqual(2);
    for (const [, init] of fetchSpy.mock.calls) {
      expect((init?.headers as Record<string, string>)[PLAYER_TOKEN_HEADER]).toBeUndefined();
    }
  });
});
