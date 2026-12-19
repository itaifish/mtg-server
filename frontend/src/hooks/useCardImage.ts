import { useEffect, useContext, useReducer } from 'react';
import { ApiClientContext } from '@/api/hooks';
import { cachedCardImageUrl, getCardImageUrl } from '@/services/cardImageCache';

/**
 * The image URL of a card, or `null` until it has loaded. The image cache
 * holds the URL, retries failed downloads and keeps Scryfall's rate limit.
 */
export function useCardImage(oracleId?: string): string | null {
  const client = useContext(ApiClientContext);
  const [, rerender] = useReducer((renders: number) => renders + 1, 0);

  useEffect(() => {
    if (!oracleId || !client || cachedCardImageUrl(oracleId) !== undefined) return;
    let cancelled = false;
    getCardImageUrl(client, oracleId)
      .then(() => {
        if (!cancelled) rerender();
      })
      // The card shows its name instead, and the next mount tries again.
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [client, oracleId]);

  return oracleId ? cachedCardImageUrl(oracleId) ?? null : null;
}
