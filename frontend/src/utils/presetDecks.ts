import presetDeckLists from './presetDecks.json';

export interface PresetDeck {
  id: string;
  name: string;
  /** Plain text in the deck builder format, with the sideboard after a "Sideboard" line. */
  text: string;
}

/** A card name and its number of copies. */
type ListEntry = readonly [string, number];

/** One deck in presetDecks.json, which the server tests read too. */
interface PresetDeckList {
  main: readonly ListEntry[];
  sideboard: readonly ListEntry[];
}

/** JSON has no tuples, so each `[name, count]` pair is checked as it is read. */
export function listEntry(entry: readonly (string | number)[]): ListEntry {
  const [cardName, count, ...rest] = entry;
  if (typeof cardName !== 'string' || typeof count !== 'number' || rest.length > 0) {
    throw new Error(`a preset deck entry is not [name, count]: ${JSON.stringify(entry)}`);
  }
  return [cardName, count];
}

const SIDEBOARD_HEADER = 'Sideboard';

function deckLines(entries: readonly ListEntry[]): string[] {
  return entries.map(([cardName, count]) => `${count} ${cardName}`);
}

/** The deck as the deck builder exports it. */
export function presetDeckText(deck: PresetDeckList): string {
  return [...deckLines(deck.main), SIDEBOARD_HEADER, ...deckLines(deck.sideboard)].join('\n');
}

/** The Modern decks the server plays in full, as their plain text exports. */
export const PRESET_DECKS: readonly PresetDeck[] = presetDeckLists.map((deck) => ({
  id: deck.id,
  name: deck.name,
  text: presetDeckText({ main: deck.main.map(listEntry), sideboard: deck.sideboard.map(listEntry) }),
}));
