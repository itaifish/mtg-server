import { useCallback, useEffect, useState } from 'react';
import { ApiError } from '@/api/client';
import { useApiClient } from '@/api/hooks';
import type { MatchView } from '@/types/api';

export const MATCH_POLL_INTERVAL_MS = 3000;
const NOT_FOUND_STATUS = 404;

export interface MatchPoll {
  match: MatchView | null;
  /** The game is not part of a match. */
  standalone: boolean;
  error: string | null;
  setMatch: (match: MatchView) => void;
}

/** Polls the match that `gameId` belongs to. With `playerId`, the response carries that player's deck. */
export function useMatch(gameId: string | undefined, playerId?: string | null): MatchPoll {
  const client = useApiClient();
  const [match, setMatch] = useState<MatchView | null>(null);
  const [standalone, setStandalone] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    if (!gameId) return;
    try {
      const res = await client.getMatch(gameId, playerId ?? undefined);
      setMatch(res.match);
      setError(null);
    } catch (e) {
      if (e instanceof ApiError && e.status === NOT_FOUND_STATUS) {
        setStandalone(true);
        return;
      }
      setError(e instanceof Error ? e.message : String(e));
    }
  }, [client, gameId, playerId]);

  useEffect(() => {
    setMatch(null);
    setStandalone(false);
  }, [gameId]);

  useEffect(() => {
    if (!gameId || standalone) return;
    void load();
    const timer = setInterval(() => void load(), MATCH_POLL_INTERVAL_MS);
    return () => clearInterval(timer);
  }, [gameId, standalone, load]);

  return { match, standalone, error, setMatch };
}
