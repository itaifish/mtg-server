import { act, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { MtgApiClient } from '@/api/client';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameFormat, GameStatus } from '@/types/enums';
import type { GameSummaryResponse, ListGamesRequest, ListGamesResponse } from '@/types/api';
import { GAME_LIST_POLL_MS, useGameList } from '../useGameList';

const ALL: ListGamesRequest = {};
const SEARCH: ListGamesRequest = { search: 'friday' };
const SLOW_SERVER = 'the server took too long';

function game(gameId: string): GameSummaryResponse {
  return { gameId, name: gameId, format: GameFormat.MODERN, status: GameStatus.WAITING_FOR_PLAYERS, playerCount: 1 };
}

const OLD = [game('old')];
const NEW = [game('new')];

interface OpenRequest {
  params: ListGamesRequest;
  answer: (games: GameSummaryResponse[]) => Promise<void>;
  fail: (message: string) => Promise<void>;
}

/** A client whose answers the test gives by hand, in any order. */
function manualClient() {
  const requests: OpenRequest[] = [];
  const listGames = vi.fn((params: ListGamesRequest) => new Promise<ListGamesResponse>((resolve, reject) => {
    requests.push({
      params,
      answer: (games) => act(async () => resolve({ games })),
      fail: (message) => act(async () => reject(new Error(message))),
    });
  }));
  return { client: { listGames } as unknown as MtgApiClient, requests };
}

const shownGames = () => useLobbyStore.getState().games;

describe('useGameList with responses out of order', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    useLobbyStore.getState().reset();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it('drops the response for old params that arrives after the response for new ones', async () => {
    const { client, requests } = manualClient();
    const { rerender } = renderHook(({ params }) => useGameList(client, params), { initialProps: { params: ALL } });
    rerender({ params: SEARCH });
    const [forAll, forSearch] = requests;
    expect(forSearch.params).toBe(SEARCH);

    await forSearch.answer(NEW);
    await forAll.answer(OLD);

    expect(shownGames()).toEqual(NEW);
  });

  it('drops the response for old params that arrives before the response for new ones', async () => {
    const { client, requests } = manualClient();
    const { rerender } = renderHook(({ params }) => useGameList(client, params), { initialProps: { params: ALL } });
    rerender({ params: SEARCH });
    const [forAll, forSearch] = requests;

    await forAll.answer(OLD);
    expect(shownGames()).toEqual([]);

    await forSearch.answer(NEW);
    expect(shownGames()).toEqual(NEW);
  });

  it('drops an earlier poll that answers after a later poll of the same params', async () => {
    const { client, requests } = manualClient();
    renderHook(() => useGameList(client, ALL));
    act(() => { vi.advanceTimersByTime(GAME_LIST_POLL_MS); });
    const [first, second] = requests;

    await second.answer(NEW);
    await first.answer(OLD);

    expect(shownGames()).toEqual(NEW);
  });

  it('shows an earlier poll that answers first, then the later one', async () => {
    const { client, requests } = manualClient();
    renderHook(() => useGameList(client, ALL));
    act(() => { vi.advanceTimersByTime(GAME_LIST_POLL_MS); });
    const [first, second] = requests;

    await first.answer(OLD);
    expect(shownGames()).toEqual(OLD);

    await second.answer(NEW);
    expect(shownGames()).toEqual(NEW);
  });

  it('does not report the failure of a poll that a later poll already answered', async () => {
    const { client, requests } = manualClient();
    const { result } = renderHook(() => useGameList(client, ALL));
    act(() => { vi.advanceTimersByTime(GAME_LIST_POLL_MS); });
    const [first, second] = requests;

    await second.answer(NEW);
    await first.fail(SLOW_SERVER);

    expect(result.current.load).toEqual({ kind: 'ready' });
    expect(shownGames()).toEqual(NEW);
  });

  it('reports the failure of the latest poll', async () => {
    const { client, requests } = manualClient();
    const { result } = renderHook(() => useGameList(client, ALL));

    await requests[0].fail(SLOW_SERVER);

    expect(result.current.load).toEqual({ kind: 'failed', message: SLOW_SERVER });
  });
});
