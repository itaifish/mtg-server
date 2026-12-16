import { useCallback, useEffect, useState } from 'react';
import type { MtgApiClient } from '@/api/client';
import type { ListGamesRequest } from '@/types/api';
import { useLobbyStore } from '@/stores/lobbyStore';

export const GAME_LIST_POLL_MS = 3000;

export type GameListLoad =
  | { kind: 'loading' }
  | { kind: 'ready' }
  | { kind: 'failed'; message: string };

/**
 * Polls the lobby list into the lobby store and says whether the last poll worked. A failed
 * poll keeps the games from the last good one on screen.
 */
export function useGameList(client: MtgApiClient, params: ListGamesRequest): { load: GameListLoad; retry: () => void } {
  const [load, setLoad] = useState<GameListLoad>({ kind: 'loading' });

  const poll = useCallback(async () => {
    try {
      const res = await client.listGames(params);
      useLobbyStore.setState({ games: res.games });
      setLoad({ kind: 'ready' });
    } catch (e) {
      setLoad({ kind: 'failed', message: e instanceof Error ? e.message : String(e) });
    }
  }, [client, params]);

  useEffect(() => {
    void poll();
    const interval = setInterval(() => void poll(), GAME_LIST_POLL_MS);
    return () => clearInterval(interval);
  }, [poll]);

  return { load, retry: () => void poll() };
}
