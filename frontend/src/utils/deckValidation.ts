import type { DecklistEntry } from '@/types/models';
import type { ParsedDeck } from '@/utils/decklist';
import { countCards } from '@/utils/decklist';
import { MODERN_BANNED } from '@/utils/deckModernBanned';

const FORMAT_NAME = 'Modern';
const MIN_MAIN_CARDS = 60;
const MAX_SIDEBOARD_CARDS = 15;
const MAX_COPIES = 4;

/** CR 205.4c: these lands have the basic supertype, so a deck can run any number of them. */
const BASIC_LAND_NAMES: ReadonlySet<string> = new Set([
  'Plains',
  'Island',
  'Swamp',
  'Mountain',
  'Forest',
  'Wastes',
  'Snow-Covered Plains',
  'Snow-Covered Island',
  'Snow-Covered Swamp',
  'Snow-Covered Mountain',
  'Snow-Covered Forest',
]);

function copiesByName(entries: DecklistEntry[]): Map<string, number> {
  const copies = new Map<string, number>();
  for (const entry of entries) {
    copies.set(entry.cardName, (copies.get(entry.cardName) ?? 0) + entry.count);
  }
  return copies;
}

/**
 * The Modern rules that `deck` breaks, in the words the server uses when it
 * rejects the deck. Cards the server cannot play are reported by
 * `cardsMissingFromRegistry` instead.
 */
export function modernDeckProblems(deck: ParsedDeck): string[] {
  const problems: string[] = [];
  const mainCount = countCards(deck.main);
  if (mainCount < MIN_MAIN_CARDS) {
    problems.push(`a ${FORMAT_NAME} main deck needs at least ${MIN_MAIN_CARDS} cards, and this one has ${mainCount}`);
  }
  const sideboardCount = countCards(deck.sideboard);
  if (sideboardCount > MAX_SIDEBOARD_CARDS) {
    problems.push(`a ${FORMAT_NAME} sideboard can have at most ${MAX_SIDEBOARD_CARDS} cards, and this one has ${sideboardCount}`);
  }
  const copies = copiesByName([...deck.main, ...deck.sideboard]);
  for (const name of copies.keys()) {
    if (MODERN_BANNED.has(name)) problems.push(`${name} is banned in ${FORMAT_NAME}`);
  }
  for (const [name, count] of copies) {
    if (count > MAX_COPIES && !BASIC_LAND_NAMES.has(name)) {
      problems.push(
        `${name}: a ${FORMAT_NAME} deck can have at most ${MAX_COPIES} copies of a card other than a basic land, counting the sideboard, and this one has ${count}`,
      );
    }
  }
  return problems;
}
