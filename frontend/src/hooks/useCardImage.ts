import { useState, useEffect, useContext } from 'react';
import { ApiClientContext } from '@/api/hooks';
import { getCardImageUrl } from '@/services/cardImageCache';

export const MAX_RETRIES = 2;
export const RETRY_DELAY_MS = 1000;

/** The image URL of a card. A failed lookup is retried, and each retry waits longer than the one before. */
export function useCardImage(oracleId?: string): string | null {
  const client = useContext(ApiClientContext);
  const [imageUrl, setImageUrl] = useState<string | null>(null);

  useEffect(() => {
    if (!oracleId || !client) return;
    let cancelled = false;
    let retries = 0;
    let timer: ReturnType<typeof setTimeout> | undefined;

    const retry = () => {
      if (cancelled || retries >= MAX_RETRIES) return;
      retries++;
      timer = setTimeout(attempt, RETRY_DELAY_MS * retries);
    };

    const attempt = () => {
      getCardImageUrl(client, oracleId)
        .then((url) => {
          if (cancelled) return;
          if (url) {
            setImageUrl(url);
          } else {
            retry();
          }
        })
        .catch(retry);
    };
    attempt();

    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [client, oracleId]);

  return oracleId ? imageUrl : null;
}
