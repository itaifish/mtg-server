import { describe, expect, it } from 'vitest';
import type { GameClockInfo } from '@/types/api';
import type { PlayerInfo } from '@/types/models';
import { gameEndReason } from '../gameEndReason';

function player(playerId: string, name: string, overrides: Partial<PlayerInfo> = {}): PlayerInfo {
  return {
    playerId,
    name,
    lifeTotal: 20,
    ready: true,
    handSize: 0,
    librarySize: 50,
    poisonCounters: 0,
    mulliganCount: 0,
    hasKept: true,
    energy: 0,
    ...overrides,
  };
}

function clock(timedOutPlayerId?: string): GameClockInfo {
  return { players: [], ...(timedOutPlayerId ? { timedOutPlayerId } : {}) };
}

describe('gameEndReason', () => {
  it('says when the clock ran out', () => {
    const players = [player('a', 'Alice', { hasLost: true }), player('b', 'Bob')];

    expect(gameEndReason(players, clock('a'))).toBe('Alice ran out of time.');
  });

  it('says when life reached zero', () => {
    const players = [player('a', 'Alice'), player('b', 'Bob', { lifeTotal: 0, hasLost: true })];

    expect(gameEndReason(players)).toBe("Bob's life total reached 0.");
  });

  it('says when poison counters did it', () => {
    const players = [player('a', 'Alice', { poisonCounters: 10, hasLost: true }), player('b', 'Bob')];

    expect(gameEndReason(players)).toBe('Alice has 10 or more poison counters.');
  });

  it('says nothing for a concession, which the state does not record', () => {
    const players = [player('a', 'Alice', { hasLost: true }), player('b', 'Bob')];

    expect(gameEndReason(players)).toBeNull();
  });

  it('says nothing when both players lost', () => {
    const players = [player('a', 'Alice', { hasLost: true }), player('b', 'Bob', { hasLost: true })];

    expect(gameEndReason(players, clock('a'))).toBeNull();
  });
});
