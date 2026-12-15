/**
 * The secret player tokens the server issued to this client. The server
 * accepts a request for a player only when the request carries that player's
 * token.
 *
 * Tokens are kept in localStorage for `PLAYER_TOKEN_TTL_MS`, so a player can
 * close the browser and resume the game later. Anyone who opens the same
 * browser profile in that time can resume the seat as well. A browser that
 * refuses localStorage keeps the tokens in memory only.
 *
 * Every tab sees every saved seat. Each tab also records in sessionStorage
 * which seat it plays, so two tabs seated in one game keep their seats apart.
 */
const STORAGE_KEY_PREFIX = 'mtg-player-token:';
const ACTIVE_SEAT_KEY_PREFIX = 'mtg-active-seat:';
const KEY_PART_SEPARATOR = '/';
const MS_PER_HOUR = 60 * 60 * 1000;
export const PLAYER_TOKEN_TTL_HOURS = 24;
export const PLAYER_TOKEN_TTL_MS = PLAYER_TOKEN_TTL_HOURS * MS_PER_HOUR;

export interface Seat {
  gameId: string;
  playerId: string;
}

interface SavedToken {
  token: string;
  expiresAt: number;
}

const tokens = new Map<string, SavedToken>();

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
function storageOf(read: () => Storage | undefined): Storage | null {
  try {
    return read() ?? null;
  } catch {
    return null;
  }
}

const savedStore = (): Storage | null => storageOf(() => globalThis.localStorage);
const tabStore = (): Storage | null => storageOf(() => globalThis.sessionStorage);

function writeItem(store: Storage | null, key: string, value: string): void {
  try {
    store?.setItem(key, value);
  } catch {
    // Storage is full or blocked. The value still works until the page reloads.
  }
}

function isSavedToken(value: unknown): value is SavedToken {
  if (typeof value !== 'object' || value === null) return false;
  const candidate = value as Record<string, unknown>;
  return typeof candidate.token === 'string' && typeof candidate.expiresAt === 'number';
}

function parseSavedToken(raw: string): SavedToken | null {
  try {
    const parsed: unknown = JSON.parse(raw);
    return isSavedToken(parsed) ? parsed : null;
  } catch {
    return null;
  }
}

function isExpired(saved: SavedToken): boolean {
  return saved.expiresAt <= Date.now();
}

function storedSeatKeys(store: Storage): string[] {
  const keys: string[] = [];
  for (let index = 0; index < store.length; index++) {
    const key = store.key(index);
    if (key?.startsWith(STORAGE_KEY_PREFIX)) keys.push(key.slice(STORAGE_KEY_PREFIX.length));
  }
  return keys;
}

function dropSeat(key: string): void {
  tokens.delete(key);
  savedStore()?.removeItem(STORAGE_KEY_PREFIX + key);
  const seat = seatOfKey(key);
  const tab = tabStore();
  if (seat && tab?.getItem(ACTIVE_SEAT_KEY_PREFIX + encodeURIComponent(seat.gameId)) === seat.playerId) {
    tab.removeItem(ACTIVE_SEAT_KEY_PREFIX + encodeURIComponent(seat.gameId));
  }
}

/** The live token of a seat. An expired or unreadable entry is removed. */
function liveToken(key: string): SavedToken | undefined {
  const remembered = tokens.get(key);
  const raw = remembered ? null : savedStore()?.getItem(STORAGE_KEY_PREFIX + key);
  const saved = remembered ?? (raw ? parseSavedToken(raw) : null);
  if (!saved) {
    if (raw) dropSeat(key);
    return undefined;
  }
  if (isExpired(saved)) {
    dropSeat(key);
    return undefined;
  }
  tokens.set(key, saved);
  return saved;
}

/** Records that this tab plays `playerId` in `gameId`. */
export function markActiveSeat(gameId: string, playerId: string): void {
  writeItem(tabStore(), ACTIVE_SEAT_KEY_PREFIX + encodeURIComponent(gameId), playerId);
}

/** The seat this tab plays in `gameId`, when it still has a live token. */
export function activeSeatFor(gameId: string): Seat | undefined {
  const playerId = tabStore()?.getItem(ACTIVE_SEAT_KEY_PREFIX + encodeURIComponent(gameId));
  if (!playerId || !playerTokenFor(gameId, playerId)) return undefined;
  return { gameId, playerId };
}

export function rememberPlayerToken(gameId: string, playerId: string, token: string): void {
  const key = seatKey(gameId, playerId);
  const saved: SavedToken = { token, expiresAt: Date.now() + PLAYER_TOKEN_TTL_MS };
  tokens.set(key, saved);
  writeItem(savedStore(), STORAGE_KEY_PREFIX + key, JSON.stringify(saved));
  markActiveSeat(gameId, playerId);
}

export function playerTokenFor(gameId: string, playerId: string): string | undefined {
  return liveToken(seatKey(gameId, playerId))?.token;
}

export function forgetPlayerToken(gameId: string, playerId: string): void {
  dropSeat(seatKey(gameId, playerId));
}

export function forgetAllPlayerTokens(): void {
  const store = savedStore();
  const keys = new Set([...tokens.keys(), ...(store ? storedSeatKeys(store) : [])]);
  for (const key of keys) dropSeat(key);
}

/** Moves the plain tokens that earlier builds kept in sessionStorage into localStorage. */
function migrateTabTokens(): void {
  const tab = tabStore();
  if (!tab) return;
  for (const key of storedSeatKeys(tab)) {
    const token = tab.getItem(STORAGE_KEY_PREFIX + key);
    tab.removeItem(STORAGE_KEY_PREFIX + key);
    const seat = seatOfKey(key);
    if (token && seat) rememberPlayerToken(seat.gameId, seat.playerId, token);
  }
}

migrateTabTokens();

/** Every seat this browser holds a live token for. With `gameId`, only the seats in that game. */
export function rememberedSeats(gameId?: string): Seat[] {
  const store = savedStore();
  const keys = new Set([...tokens.keys(), ...(store ? storedSeatKeys(store) : [])]);
  return [...keys]
    .filter((key) => liveToken(key) !== undefined)
    .map(seatOfKey)
    .filter((seat): seat is Seat => seat !== null && (gameId === undefined || seat.gameId === gameId));
}
