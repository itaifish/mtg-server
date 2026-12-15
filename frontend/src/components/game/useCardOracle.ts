import { useEffect, useState } from 'react';
import { useApiClient } from '@/api/hooks';

export interface CardOracle {
  name: string;
  typeLine: string;
  oracleText: string;
  manaCost?: string;
  power?: string;
  toughness?: string;
}

interface ScryfallCard {
  name: string;
  type_line?: string;
  oracle_text?: string;
  mana_cost?: string;
  power?: string;
  toughness?: string;
  card_faces?: {
    name?: string;
    type_line?: string;
    oracle_text?: string;
    mana_cost?: string;
    power?: string;
    toughness?: string;
  }[];
}

interface ScryfallSearchResponse {
  data?: ScryfallCard[];
}

const oracleCache = new Map<string, Promise<CardOracle | null>>();
const SCRYFALL_SEARCH_URL = 'https://api.scryfall.com/cards/search';

function firstFace(card: ScryfallCard): ScryfallCard {
  const face = card.card_faces?.[0];
  if (!face) return card;
  return {
    ...card,
    name: face.name ?? card.name,
    type_line: face.type_line ?? card.type_line,
    oracle_text: face.oracle_text ?? card.oracle_text,
    mana_cost: face.mana_cost ?? card.mana_cost,
    power: face.power ?? card.power,
    toughness: face.toughness ?? card.toughness,
  };
}

async function fetchOracle(
  client: ReturnType<typeof useApiClient>,
  oracleId: string,
): Promise<CardOracle | null> {
  const query = encodeURIComponent(`oracleid:${oracleId}`);
  const response = await client.fetchRaw(`${SCRYFALL_SEARCH_URL}?q=${query}&unique=cards`);
  if (!response.ok) return null;

  const body = (await response.json()) as ScryfallSearchResponse;
  const card = body.data?.[0];
  if (!card) return null;

  const face = firstFace(card);
  return {
    name: face.name,
    typeLine: face.type_line ?? '',
    oracleText: face.oracle_text ?? '',
    manaCost: face.mana_cost,
    power: face.power,
    toughness: face.toughness,
  };
}

/** Card text from Scryfall. The image still comes through the backend card-image hook. */
export function useCardOracle(oracleId?: string): { data: CardOracle | null; loading: boolean } {
  const client = useApiClient();
  const [data, setData] = useState<CardOracle | null>(null);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    if (!oracleId) {
      setData(null);
      setLoading(false);
      return;
    }

    let cancelled = false;
    setData(null);
    setLoading(true);

    let pending = oracleCache.get(oracleId);
    if (!pending) {
      pending = fetchOracle(client, oracleId).catch(() => null);
      oracleCache.set(oracleId, pending);
    }

    pending.then((oracle) => {
      if (cancelled) return;
      setData(oracle);
      setLoading(false);
    });

    return () => {
      cancelled = true;
    };
  }, [client, oracleId]);

  return { data, loading };
}