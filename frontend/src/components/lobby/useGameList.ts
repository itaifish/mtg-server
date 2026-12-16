import { useCallback, useEffect, useRef, useState } from 'react';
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
  const lastSent = useRef(0);
  const lastShown = useRef(0);

  const poll = useCallback(async () => {
    lastSent.current += 1;
    const request = lastSent.current;
    // Responses can arrive out of order. One is dropped when a later request was shown before it.
    const claimScreen = () => {
      if (request <= lastShown.current) return false;
      lastShown.current = request;
      return true;
    };
    try {
      const res = await client.listGames(params);
      if (!claimScreen()) return;
      useLobbyStore.setState({ games: res.games });
      setLoad({ kind: 'ready' });
    } catch (e) {
      if (!claimScreen()) return;
      setLoad({ kind: 'failed', message: e instanceof Error ? e.message : String(e) });
    }
  }, [client, params]);

  useEffect(() => {
    void poll();
    const interval = setInterval(() => void poll(), GAME_LIST_POLL_MS);
    return () => {
      // The params changed or the hook unmounted. No request sent so far is shown.
      lastShown.current = lastSent.current;
      clearInterval(interval);
    };
  }, [poll]);

  return { load, retry: () => void poll() };
}
