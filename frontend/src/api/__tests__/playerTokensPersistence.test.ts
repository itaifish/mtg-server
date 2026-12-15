import { beforeEach, describe, expect, it, vi } from 'vitest';

type TokenModule = typeof import('../playerTokens');

async function freshModule(): Promise<TokenModule> {
  vi.resetModules();
  return import('../playerTokens');
}

describe('player token persistence', () => {
  beforeEach(() => {
    sessionStorage.clear();
    localStorage.clear();
  });

  it('keeps a seat across a module reload through localStorage', async () => {
    const first = await freshModule();
    first.rememberPlayerToken('game-1', 'player-1', 'secret-1');

    const reloaded = await freshModule();

    expect(reloaded.playerTokenFor('game-1', 'player-1')).toBe('secret-1');
  });

  it('stores the token under a key made of the game and the player', async () => {
    const tokens = await freshModule();
    tokens.rememberPlayerToken('game/1', 'player/1', 'secret-1');

    const stored = JSON.parse(localStorage.getItem('mtg-player-token:game%2F1/player%2F1') ?? 'null') as { token: string };
    expect(stored.token).toBe('secret-1');
  });

  it('forgets a seat in storage as well as in memory', async () => {
    const tokens = await freshModule();
    tokens.rememberPlayerToken('game-1', 'player-1', 'secret-1');

    tokens.forgetPlayerToken('game-1', 'player-1');

    expect(tokens.playerTokenFor('game-1', 'player-1')).toBeUndefined();
    expect(localStorage.length).toBe(0);
  });

  it('forgets every seat', async () => {
    const tokens = await freshModule();
    tokens.rememberPlayerToken('game-1', 'player-1', 'secret-1');
    tokens.rememberPlayerToken('game-2', 'player-2', 'secret-2');

    tokens.forgetAllPlayerTokens();

    expect(tokens.rememberedSeats()).toEqual([]);
    expect(localStorage.length).toBe(0);
  });

  it('lists the seats of one game', async () => {
    const tokens = await freshModule();
    tokens.rememberPlayerToken('game-1', 'player-1', 'secret-1');
    tokens.rememberPlayerToken('game-1', 'player-2', 'secret-2');
    tokens.rememberPlayerToken('game-2', 'player-1', 'secret-3');

    expect(tokens.rememberedSeats('game-1')).toEqual([
      { gameId: 'game-1', playerId: 'player-1' },
      { gameId: 'game-1', playerId: 'player-2' },
    ]);
    expect(tokens.rememberedSeats()).toHaveLength(3);
  });
});
