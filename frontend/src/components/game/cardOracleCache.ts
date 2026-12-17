import type { MtgApiClient } from '@/api/client';
import type { CardColor, CardFace } from '@/types/api';

export interface CardOracle {
  name: string;
  typeLine: string;
  oracleText: string;
  manaCost?: string;
  power?: string;
  toughness?: string;
  loyalty?: string;
  colors?: CardColor[];
  imageUrl?: string;
  /** Both faces of a split or double-faced card, front face first. */
  faces?: CardFace[];
}

const oracleCache = new Map<string, Promise<CardOracle | null>>();

/** Drops cached card data. Tests use this to keep cases independent. */
export function clearCardOracleCache(): void {
  oracleCache.clear();
}

async function fetchOracle(
  client: MtgApiClient,
  cardName: string,
): Promise<CardOracle | null> {
  try {
    const { card } = await client.getCard(cardName);
    const face = card.faces.find((candidate) => candidate.name === cardName);
    return {
      name: face?.name ?? card.name,
      typeLine: face?.typeLine ?? card.typeLine,
      oracleText: face?.oracleText ?? card.oracleText,
      manaCost: face?.manaCost ?? card.manaCost,
      power: face?.power ?? card.power,
      toughness: face?.toughness ?? card.toughness,
      loyalty: face?.loyalty ?? card.loyalty,
      colors: face?.colors ?? card.colors,
      imageUrl: card.imageUrl,
      faces: card.faces,
    };
  } catch {
    return null;
  }
}

export function cachedOracle(
  client: MtgApiClient,
  cardName: string,
): Promise<CardOracle | null> {
  let pending = oracleCache.get(cardName);
  if (!pending) {
    pending = fetchOracle(client, cardName);
    oracleCache.set(cardName, pending);
  }
  return pending;
}