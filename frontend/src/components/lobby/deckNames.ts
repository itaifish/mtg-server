/**
 * The deck this browser brought to each game, by name. The server does not store deck names,
 * so only the browser that picked the deck can show it.
 */
const DECK_NAMES_KEY = 'mtg-lobby-deck-names';
/** Seats expire after a day, so a short list covers every game a player can still see. */
const MAX_REMEMBERED_GAMES = 50;

type DeckNames = Record<string, string>;

function readDeckNames(): DeckNames {
  try {
    const parsed: unknown = JSON.parse(localStorage.getItem(DECK_NAMES_KEY) ?? '{}');
    return parsed && typeof parsed === 'object' && !Array.isArray(parsed) ? (parsed as DeckNames) : {};
  } catch {
    return {};
  }
}

export function rememberDeckName(gameId: string, deckName: string): void {
  const names = readDeckNames();
  delete names[gameId];
  names[gameId] = deckName;
  const kept = Object.entries(names).slice(-MAX_REMEMBERED_GAMES);
  try {
    localStorage.setItem(DECK_NAMES_KEY, JSON.stringify(Object.fromEntries(kept)));
  } catch {
    // A full or blocked localStorage only loses the label.
  }
}

export function deckNameFor(gameId: string): string | undefined {
  const name = readDeckNames()[gameId];
  return typeof name === 'string' ? name : undefined;
}
