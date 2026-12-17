import { useContext, useEffect, useState } from 'react';
import { ApiClientContext } from '@/api/apiClientContext';
import { cachedOracle } from './cardOracleCache';
import type { CardOracle } from './cardOracleCache';


/**
 * The card text of several cards at once, for a list such as the creatures
 * that can be tapped for convoke. Names arrive sorted and without repeats.
 * Outside an API provider, as in a component test, the map stays empty.
 */
export function useCardOracles(cardNames: readonly string[]): ReadonlyMap<string, CardOracle | null> {
  const client = useContext(ApiClientContext);
  const [data, setData] = useState<ReadonlyMap<string, CardOracle | null>>(new Map());
  const key = cardNames.join('|');

  useEffect(() => {
    if (!client) return;
    let cancelled = false;
    const names = key === '' ? [] : key.split('|');
    Promise.all(names.map((name) => cachedOracle(client, name).then((oracle) => [name, oracle] as const)))
      .then((entries) => {
        if (!cancelled) setData(new Map(entries));
      });
    return () => {
      cancelled = true;
    };
  }, [client, key]);

  return data;
}