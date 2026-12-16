import { beforeEach, describe, expect, it } from 'vitest';
import { forgetAllPlayerTokens, rememberPlayerToken } from '../../api/playerTokens';
import { useLobbyStore } from '../lobbyStore';

describe('lobby seat restore', () => {
  beforeEach(() => {
    useLobbyStore.getState().reset();
    forgetAllPlayerTokens();
    sessionStorage.clear();
  });

  it('takes back a seat this tab holds a token for', () => {
    rememberPlayerToken('game-1', 'player-1', 'secret-1');

    expect(useLobbyStore.getState().restoreSeat('game-1')).toBe(true);
    expect(useLobbyStore.getState().gameId).toBe('game-1');
    expect(useLobbyStore.getState().playerId).toBe('player-1');
  });

  it('has no seat for a game without a token', () => {
    expect(useLobbyStore.getState().restoreSeat('game-1')).toBe(false);
    expect(useLobbyStore.getState().gameId).toBeNull();
  });

  it('does not guess between several seats', () => {
    rememberPlayerToken('game-1', 'player-1', 'secret-1');
    rememberPlayerToken('game-2', 'player-2', 'secret-2');

    expect(useLobbyStore.getState().restoreSeat()).toBe(false);
    expect(useLobbyStore.getState().restoreSeat('game-2')).toBe(true);
    expect(useLobbyStore.getState().gameId).toBe('game-2');
  });
});