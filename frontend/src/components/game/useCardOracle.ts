import { useEffect, useState } from 'react';
import { useApiClient } from '@/api/hooks';
import { cachedOracle, clearCardOracleCache } from './cardOracleCache';
import type { CardOracle } from './cardOracleCache';

export { clearCardOracleCache };
export type { CardOracle };

/** Card text from the server's GetCard operation, cached by exact name. */
export function useCardOracle(cardName?: string): { data: CardOracle | null; loading: boolean } {
  const client = useApiClient();
  const [data, setData] = useState<CardOracle | null>(null);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    if (!cardName) {
      setData(null);
      setLoading(false);
      return;
    }

    let cancelled = false;
    setData(null);
    setLoading(true);

    cachedOracle(client, cardName).then((oracle) => {
      if (cancelled) return;
      setData(oracle);
      setLoading(false);
    });

    return () => {
      cancelled = true;
    };
  }, [client, cardName]);

  return { data, loading };
}