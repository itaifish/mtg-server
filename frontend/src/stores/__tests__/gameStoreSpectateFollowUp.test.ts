import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { GAME_FOLLOW_UP_POLL_MS, GAME_POLL_INTERVAL_MS, useGameStore } from '../gameStore';
import type { MtgApiClient } from '../../api/client';
import type { GetGameStateResponse } from '../../types/api';
import { GameStatus } from '../../types/enums';

function state(actionCount: number, status: GameStatus = GameStatus.IN_PROGRESS): GetGameStateResponse {
  return { gameId: 'g1', status, players: [], turnNumber: 1, actionCount };
}

function spectate(getGameState: ReturnType<typeof vi.fn>) {
  useGameStore.getState().startSpectating({ getGameState } as unknown as MtgApiClient, 'g1');
}

describe('gameStore spectator follow-up polls', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    useGameStore.getState().reset();
  });

  afterEach(() => {
    useGameStore.getState().reset();
    vi.useRealTimers();
  });

  it('polls again soon after a poll finds the game moved on, then returns to the interval', async () => {
    const getGameState = vi.fn()
      .mockResolvedValueOnce(state(1))
      .mockResolvedValueOnce(state(2))
      .mockResolvedValue(state(2));
    spectate(getGameState);
    await vi.advanceTimersByTimeAsync(0);
    expect(getGameState).toHaveBeenCalledTimes(1);

    await vi.advanceTimersByTimeAsync(GAME_FOLLOW_UP_POLL_MS);
    expect(getGameState).toHaveBeenCalledTimes(1);

    await vi.advanceTimersByTimeAsync(GAME_POLL_INTERVAL_MS - GAME_FOLLOW_UP_POLL_MS);
    expect(getGameState).toHaveBeenCalledTimes(2);

    await vi.advanceTimersByTimeAsync(GAME_FOLLOW_UP_POLL_MS);
    expect(getGameState).toHaveBeenCalledTimes(3);

    await vi.advanceTimersByTimeAsync(GAME_FOLLOW_UP_POLL_MS);
    expect(getGameState).toHaveBeenCalledTimes(3);
  });

  it('stops the follow-up poll when the spectator leaves', async () => {
    const getGameState = vi.fn().mockResolvedValueOnce(state(1)).mockResolvedValue(state(2));
    spectate(getGameState);
    await vi.advanceTimersByTimeAsync(GAME_POLL_INTERVAL_MS);
    expect(getGameState).toHaveBeenCalledTimes(2);

    useGameStore.getState().stopPolling();
    await vi.advanceTimersByTimeAsync(GAME_FOLLOW_UP_POLL_MS);
    expect(getGameState).toHaveBeenCalledTimes(2);
  });

  it('does not poll again after the poll that finds the game finished', async () => {
    const getGameState = vi.fn().mockResolvedValueOnce(state(1)).mockResolvedValue(state(2, GameStatus.FINISHED));
    spectate(getGameState);
    await vi.advanceTimersByTimeAsync(GAME_POLL_INTERVAL_MS);
    await vi.advanceTimersByTimeAsync(GAME_FOLLOW_UP_POLL_MS);

    expect(getGameState).toHaveBeenCalledTimes(2);
  });
});
