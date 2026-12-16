import type { DecklistEntry } from '@/types/models';
import type { MatchDeck } from '@/types/api';

export type DeckPart = keyof MatchDeck;

const OTHER_PART = { decklist: 'sideboard', sideboard: 'decklist' } as const satisfies Record<DeckPart, DeckPart>;

/** CR 100.2a: a Modern main deck holds at least 60 cards. */
export const MIN_MAIN_DECK_CARDS = 60;
/** CR 100.4a: a Constructed sideboard holds at most 15 cards. */
export const MAX_SIDEBOARD_CARDS = 15;

export function cardCount(entries: DecklistEntry[]): number {
  return entries.reduce((total, entry) => total + entry.count, 0);
}

function withCount(entries: DecklistEntry[], cardName: string, change: number): DecklistEntry[] {
  const existing = entries.find((entry) => entry.cardName === cardName);
  if (!existing) return change > 0 ? [...entries, { cardName, count: change }] : entries;
  return entries
    .map((entry) => (entry.cardName === cardName ? { ...entry, count: entry.count + change } : entry))
    .filter((entry) => entry.count > 0);
}

/** Moves one copy of `cardName` out of `from` into the other part of the deck. */
export function moveCard(deck: MatchDeck, cardName: string, from: DeckPart): MatchDeck {
  if (!deck[from].some((entry) => entry.cardName === cardName)) return deck;
  const to = OTHER_PART[from];
  const moved: MatchDeck = { ...deck };
  moved[from] = withCount(deck[from], cardName, -1);
  moved[to] = withCount(deck[to], cardName, 1);
  return moved;
}

/** Why the server would refuse the deck, when the card counts already show it. The server checks every rule. */
export function deckProblem(deck: MatchDeck): string | null {
  const main = cardCount(deck.decklist);
  if (main < MIN_MAIN_DECK_CARDS) return `The main deck needs at least ${MIN_MAIN_DECK_CARDS} cards and has ${main}.`;
  const side = cardCount(deck.sideboard);
  if (side > MAX_SIDEBOARD_CARDS) return `The sideboard can hold at most ${MAX_SIDEBOARD_CARDS} cards and has ${side}.`;
  return null;
}
