import { renderHook } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import type { MtgApiClient } from '@/api/client';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useGameList } from '../useGameList';

const PARAMS = {};

function deferredClient() {
  let resolve: (value: { games: [] }) => void = () => {};
  const listGames = vi.fn(
    () =>
      new Promise<{ games: [] }>((res) => {
        resolve = res;
      }),
  );
  return {
    client: { listGames } as unknown as MtgApiClient,
    resolve: () => resolve({ games: [] }),
  };
}

describe('useGameList after unmount', () => {
  it('ignores a poll that succeeds after the hook unmounts', async () => {
    const pending = deferredClient();
    const setState = vi.spyOn(useLobbyStore, 'setState');
    const { unmount } = renderHook(() => useGameList(pending.client, PARAMS));

    unmount();
    pending.resolve();
    await Promise.resolve();

    expect(setState).not.toHaveBeenCalledWith({ games: [] });
    setState.mockRestore();
  });
});
