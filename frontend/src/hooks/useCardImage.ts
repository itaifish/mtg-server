import { useState, useEffect, useContext, useRef } from 'react';
import { ApiClientContext } from '@/api/hooks';
import { getCardImageUrl } from '@/services/cardImageCache';

const MAX_RETRIES = 2;
const RETRY_DELAY_MS = 1000;

/** The image URL of a card. A failed lookup is retried, and each retry waits longer than the one before. */
export function useCardImage(oracleId?: string): string | null {
  const client = useContext(ApiClientContext);
  const [imageUrl, setImageUrl] = useState<string | null>(null);
  const retryRef = useRef(0);

  useEffect(() => {
    if (!oracleId || !client) return;
    let cancelled = false;
    retryRef.current = 0;

    const attempt = () => {
      getCardImageUrl(client, oracleId).then((url) => {
        if (cancelled) return;
        if (url) {
          setImageUrl(url);
        } else if (retryRef.current < MAX_RETRIES) {
          retryRef.current++;
          setTimeout(attempt, RETRY_DELAY_MS * retryRef.current);
        }
      });
    };
    attempt();

    return () => { cancelled = true; };
  }, [client, oracleId]);

  return oracleId ? imageUrl : null;
}
