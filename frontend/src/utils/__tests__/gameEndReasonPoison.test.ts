import { describe, expect, it } from 'vitest';
import { gameEndReason } from '../gameEndReason';

const ALICE = { playerId: 'a', name: 'Alice', lifeTotal: 20, hasLost: true };
const BOB = { playerId: 'b', name: 'Bob', lifeTotal: 20, poisonCounters: 0 };

describe('gameEndReason with poison counters', () => {
  it.each([10, 11, 14])('does not claim an exact count at %i counters', (poisonCounters) => {
    expect(gameEndReason([{ ...ALICE, poisonCounters }, BOB])).toBe('Alice has 10 or more poison counters.');
  });

  it('says nothing at nine counters', () => {
    expect(gameEndReason([{ ...ALICE, poisonCounters: 9 }, BOB])).toBeNull();
  });
});
