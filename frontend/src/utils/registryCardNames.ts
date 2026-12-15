import type { MtgApiClient } from '@/api/client';
import type { ImplementedCard } from '@/types/api';
import type { DecklistEntry } from '@/types/models';

const PAGE_SIZE = 250;

type CardListClient = Pick<MtgApiClient, 'listImplementedCards'>;

let cache: Promise<ImplementedCard[]> | null = null;

async function fetchAllPages(client: CardListClient): Promise<ImplementedCard[]> {
  const cards: ImplementedCard[] = [];
  let offset: number | undefined = 0;
  do {
    const page = await client.listImplementedCards({ limit: PAGE_SIZE, offset });
    cards.push(...page.cards);
    offset = page.nextOffset;
  } while (offset != null);
  return cards;
}

/**
 * The cards the server can play, fetched once per session. Later callers share
 * the same request; a failed request is retried by the next caller.
 */
export function loadImplementedCards(client: CardListClient): Promise<ImplementedCard[]> {
  if (!cache) {
    cache = fetchAllPages(client).catch((error: unknown) => {
      cache = null;
      throw error;
    });
  }
  return cache;
}

/** Drops the cached list. Tests use this to keep cases independent. */
export function resetImplementedCardsCache(): void {
  cache = null;
}

/** The names in `entries` that the server cannot build yet, each listed once, in deck order. */
export function cardsMissingFromRegistry(
  entries: DecklistEntry[],
  knownNames: ReadonlySet<string>,
): string[] {
  const missing = entries
    .map((entry) => entry.cardName)
    .filter((name) => !knownNames.has(name));
  return [...new Set(missing)];
}