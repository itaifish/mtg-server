import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { GAME_FOLLOW_UP_POLL_MS, useGameStore } from '../gameStore';
import type { MtgApiClient } from '../../api/client';
import type { GetGameStateResponse, StackEntryInfo } from '../../types/api';
import { GamePhase, GameStatus } from '../../types/enums';

const POLL_MS = 2000;
const TRIGGER: StackEntryInfo = { name: 'Simic Growth Chamber ability', controller: 'p1' };

function state(actionCount: number, overrides: Partial<GetGameStateResponse> = {}): GetGameStateResponse {
  return {
    gameId: 'g1',
    status: GameStatus.IN_PROGRESS,
    players: [],
    turnNumber: 2,
    actionCount,
    phase: GamePhase.PRECOMBAT_MAIN,
    ...overrides,
  };
}

function client(getGameState: ReturnType<typeof vi.fn>): MtgApiClient {
  return {
    getGameState,
    getLegalActions: vi.fn().mockResolvedValue({ gameId: 'g1', actionCount: 0, actions: [] }),
  } as unknown as MtgApiClient;
}

async function flushPromises(): Promise<void> {
  for (let i = 0; i < 10; i++) await Promise.resolve();
}

describe('gameStore follow-up polls and history', () => {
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
    useGameStore.getState().startPolling(client(getGameState), 'g1', 'p1', POLL_MS);

    vi.advanceTimersByTime(POLL_MS);
    await flushPromises();
    vi.advanceTimersByTime(POLL_MS);
    await flushPromises();
    expect(getGameState).toHaveBeenCalledTimes(2);

    vi.advanceTimersByTime(GAME_FOLLOW_UP_POLL_MS);
    await flushPromises();
    expect(getGameState).toHaveBeenCalledTimes(3);

    vi.advanceTimersByTime(GAME_FOLLOW_UP_POLL_MS);
    await flushPromises();
    expect(getGameState).toHaveBeenCalledTimes(3);
  });

  it('stops the follow-up poll with the polling', async () => {
    const getGameState = vi.fn().mockResolvedValueOnce(state(1)).mockResolvedValue(state(2));
    useGameStore.getState().startPolling(client(getGameState), 'g1', 'p1', POLL_MS);
    vi.advanceTimersByTime(POLL_MS);
    await flushPromises();
    vi.advanceTimersByTime(POLL_MS);
    await flushPromises();

    useGameStore.getState().stopPolling();
    vi.advanceTimersByTime(GAME_FOLLOW_UP_POLL_MS);
    await flushPromises();
    expect(getGameState).toHaveBeenCalledTimes(2);
  });

  it('keeps log entries that left the state and records what resolved', async () => {
    const getGameState = vi.fn()
      .mockResolvedValueOnce(state(1, { stack: [TRIGGER], recentEvents: [{ sequence: 1, text: 'Alice played Simic Growth Chamber' }] }))
      .mockResolvedValueOnce(state(2, {
        stack: [],
        pendingDecision: { playerId: 'p1', prompt: 'Choose a permanent you control', decision: { yesNo: {} } },
        recentEvents: [{ sequence: 2, text: 'Alice drew a card' }],
      }));
    const api = client(getGameState);

    await useGameStore.getState().fetchGameState(api, 'g1', 'p1');
    await useGameStore.getState().fetchGameState(api, 'g1', 'p1');

    const { eventHistory, resolvingSource } = useGameStore.getState();
    expect(eventHistory?.entries.map((entry) => entry.sequence)).toEqual([1, 2]);
    expect(resolvingSource).toBe(TRIGGER);
  });
});
