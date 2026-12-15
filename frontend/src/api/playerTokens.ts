/**
 * The secret player tokens the server issued to this client. The server
 * accepts a request for a player only when the request carries that player's
 * token.
 *
 * Tokens are kept in sessionStorage, so a page reload keeps the seat and
 * closing the tab ends it. A browser that refuses sessionStorage keeps the
 * tokens in memory only.
 */
const STORAGE_KEY_PREFIX = 'mtg-player-token:';
const KEY_PART_SEPARATOR = '/';

export interface Seat {
  gameId: string;
  playerId: string;
}

const tokens = new Map<string, string>();

function seatKey(gameId: string, playerId: string): string {
  return `${encodeURIComponent(gameId)}${KEY_PART_SEPARATOR}${encodeURIComponent(playerId)}`;
}

function seatOfKey(key: string): Seat | null {
  const parts = key.split(KEY_PART_SEPARATOR);
  if (parts.length !== 2) return null;
  try {
    return { gameId: decodeURIComponent(parts[0]), playerId: decodeURIComponent(parts[1]) };
  } catch {
    return null;
  }
}

/** Reading the property throws in a browser that blocks storage for the page. */
function sessionStore(): Storage | null {
  try {
    return globalThis.sessionStorage ?? null;
  } catch {
    return null;
  }
}

function storedSeatKeys(store: Storage): string[] {
  const keys: string[] = [];
  for (let index = 0; index < store.length; index++) {
    const key = store.key(index);
    if (key?.startsWith(STORAGE_KEY_PREFIX)) keys.push(key.slice(STORAGE_KEY_PREFIX.length));
  }
  return keys;
}

export function rememberPlayerToken(gameId: string, playerId: string, token: string): void {
  const key = seatKey(gameId, playerId);
  tokens.set(key, token);
  try {
    sessionStore()?.setItem(STORAGE_KEY_PREFIX + key, token);
  } catch {
    // Storage is full or blocked. The token still works until the page reloads.
  }
}

export function playerTokenFor(gameId: string, playerId: string): string | undefined {
  const key = seatKey(gameId, playerId);
  const remembered = tokens.get(key);
  if (remembered) return remembered;
  const stored = sessionStore()?.getItem(STORAGE_KEY_PREFIX + key);
  if (!stored) return undefined;
  tokens.set(key, stored);
  return stored;
}

export function forgetPlayerToken(gameId: string, playerId: string): void {
  const key = seatKey(gameId, playerId);
  tokens.delete(key);
  sessionStore()?.removeItem(STORAGE_KEY_PREFIX + key);
}

export function forgetAllPlayerTokens(): void {
  tokens.clear();
  const store = sessionStore();
  if (!store) return;
  for (const key of storedSeatKeys(store)) {
    store.removeItem(STORAGE_KEY_PREFIX + key);
  }
}

/** Every seat this tab holds a token for. With `gameId`, only the seats in that game. */
export function rememberedSeats(gameId?: string): Seat[] {
  const store = sessionStore();
  const keys = new Set([...tokens.keys(), ...(store ? storedSeatKeys(store) : [])]);
  return [...keys]
    .map(seatOfKey)
    .filter((seat): seat is Seat => seat !== null && (gameId === undefined || seat.gameId === gameId));
}
