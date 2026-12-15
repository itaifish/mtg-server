import { describe, it, expect, beforeEach } from 'vitest';
import {
  forgetAllPlayerTokens,
  forgetPlayerToken,
  playerTokenFor,
  rememberPlayerToken,
} from '../playerTokens';

describe('playerTokens', () => {
  beforeEach(() => {
    forgetAllPlayerTokens();
  });

  it('returns the token remembered for a game and player', () => {
    rememberPlayerToken('g1', 'p1', 'token-1');
    expect(playerTokenFor('g1', 'p1')).toBe('token-1');
  });

  it('keeps tokens of different players and games apart', () => {
    rememberPlayerToken('g1', 'p1', 'token-1');
    rememberPlayerToken('g1', 'p2', 'token-2');
    rememberPlayerToken('g2', 'p1', 'token-3');

    expect(playerTokenFor('g1', 'p1')).toBe('token-1');
    expect(playerTokenFor('g1', 'p2')).toBe('token-2');
    expect(playerTokenFor('g2', 'p1')).toBe('token-3');
  });

  it('has no token for a player it never remembered', () => {
    rememberPlayerToken('g1', 'p1', 'token-1');
    expect(playerTokenFor('g1', 'p2')).toBeUndefined();
    expect(playerTokenFor('g2', 'p1')).toBeUndefined();
  });

  it('forgets one token without touching the others', () => {
    rememberPlayerToken('g1', 'p1', 'token-1');
    rememberPlayerToken('g1', 'p2', 'token-2');

    forgetPlayerToken('g1', 'p1');

    expect(playerTokenFor('g1', 'p1')).toBeUndefined();
    expect(playerTokenFor('g1', 'p2')).toBe('token-2');
  });
});
