import type { DecklistEntry } from '@/types/models';

const ENTRY_PATTERN = /^(\d+)\s+(.+)$/;
const SIDEBOARD_HEADER = 'sideboard';

export interface ParsedDeck {
  main: DecklistEntry[];
  sideboard: DecklistEntry[];
}

/**
 * Reads a plain text deck: one "4 Lightning Bolt" entry per line. Entries
 * after a "Sideboard" line belong to the sideboard. Any other line that is
 * not an entry is skipped.
 */
export function parseDeckText(text: string): ParsedDeck {
  const deck: ParsedDeck = { main: [], sideboard: [] };
  let section = deck.main;
  for (const rawLine of text.split('\n')) {
    const line = rawLine.trim();
    if (line.toLowerCase().replace(/:$/, '') === SIDEBOARD_HEADER) {
      section = deck.sideboard;
      continue;
    }
    const match = line.match(ENTRY_PATTERN);
    if (match) section.push({ count: parseInt(match[1], 10), cardName: match[2].trim() });
  }
  return deck;
}

/** The cards a game is played with. */
export function parseMainDeck(text: string): DecklistEntry[] {
  return parseDeckText(text).main;
}

/** The cards outside the game that wish effects can reach. */
export function parseSideboard(text: string): DecklistEntry[] {
  return parseDeckText(text).sideboard;
}

export function countCards(entries: DecklistEntry[]): number {
  return entries.reduce((sum, entry) => sum + entry.count, 0);
}
