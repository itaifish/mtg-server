import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

type TokenModule = typeof import('../playerTokens');

const START = new Date('2026-12-15T12:00:00Z');
const ONE_MINUTE_MS = 60 * 1000;
const STORAGE_KEY = 'mtg-player-token:game-1/player-1';

async function freshModule(): Promise<TokenModule> {
  vi.resetModules();
  return import('../playerTokens');
}

describe('saved player tokens', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.setSystemTime(START);
    sessionStorage.clear();
    localStorage.clear();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it('keeps a seat after the tab closes', async () => {
    const first = await freshModule();
    first.rememberPlayerToken('game-1', 'player-1', 'secret-1');

    sessionStorage.clear();
    const reopened = await freshModule();

    expect(reopened.playerTokenFor('game-1', 'player-1')).toBe('secret-1');
    expect(reopened.rememberedSeats()).toEqual([{ gameId: 'game-1', playerId: 'player-1' }]);
  });

  it('keeps a token until it is 24 hours old', async () => {
    const tokens = await freshModule();
    tokens.rememberPlayerToken('game-1', 'player-1', 'secret-1');

    vi.setSystemTime(START.getTime() + tokens.PLAYER_TOKEN_TTL_MS - ONE_MINUTE_MS);
    expect((await freshModule()).playerTokenFor('game-1', 'player-1')).toBe('secret-1');

    vi.setSystemTime(START.getTime() + tokens.PLAYER_TOKEN_TTL_MS);
    const later = await freshModule();
    expect(later.playerTokenFor('game-1', 'player-1')).toBeUndefined();
    expect(localStorage.getItem(STORAGE_KEY)).toBeNull();
  });

  it('expires a token held in memory as well', async () => {
    const tokens = await freshModule();
    tokens.rememberPlayerToken('game-1', 'player-1', 'secret-1');

    vi.setSystemTime(START.getTime() + tokens.PLAYER_TOKEN_TTL_MS);

    expect(tokens.rememberedSeats()).toEqual([]);
    expect(tokens.playerTokenFor('game-1', 'player-1')).toBeUndefined();
  });

  it('removes an entry it cannot read', async () => {
    localStorage.setItem(STORAGE_KEY, 'not json');
    const tokens = await freshModule();

    expect(tokens.rememberedSeats()).toEqual([]);
    expect(localStorage.getItem(STORAGE_KEY)).toBeNull();
  });

  it('moves a token an earlier build kept in sessionStorage', async () => {
    sessionStorage.setItem(STORAGE_KEY, 'old-secret');
    const tokens = await freshModule();

    expect(tokens.playerTokenFor('game-1', 'player-1')).toBe('old-secret');
    expect(sessionStorage.getItem(STORAGE_KEY)).toBeNull();
    expect(localStorage.getItem(STORAGE_KEY)).not.toBeNull();
  });

  it('records the seat this tab plays in each game', async () => {
    const tokens = await freshModule();
    tokens.rememberPlayerToken('game-1', 'player-1', 'secret-1');
    tokens.rememberPlayerToken('game-1', 'player-2', 'secret-2');

    expect(tokens.activeSeatFor('game-1')).toEqual({ gameId: 'game-1', playerId: 'player-2' });

    tokens.markActiveSeat('game-1', 'player-1');
    expect(tokens.activeSeatFor('game-1')).toEqual({ gameId: 'game-1', playerId: 'player-1' });
  });

  it('has no active seat once its token is forgotten', async () => {
    const tokens = await freshModule();
    tokens.rememberPlayerToken('game-1', 'player-1', 'secret-1');

    tokens.forgetPlayerToken('game-1', 'player-1');

    expect(tokens.activeSeatFor('game-1')).toBeUndefined();
    expect(sessionStorage.length).toBe(0);
  });
});
