import { describe, expect, it } from 'vitest';
import type { PlayerInfo } from '@/types/models';
import { boardSeats } from '../boardSeats';

const alice = { playerId: 'a', name: 'Alice', handSize: 5, librarySize: 50 } as PlayerInfo;
const bob = { playerId: 'b', name: 'Bob', handSize: 7, librarySize: 45 } as PlayerInfo;

describe('boardSeats', () => {
  it('puts the viewer on the near side and hides only the opponent hand', () => {
    expect(boardSeats([alice, bob], 'b')).toEqual({
      nearPlayerId: 'b',
      nearHiddenHandSize: 0,
      nearLibrarySize: 45,
      farHandSize: 5,
      farLibrarySize: 50,
    });
  });

  it('puts a viewer with no seat at the first player and shows both hands face down', () => {
    expect(boardSeats([alice, bob], null)).toEqual({
      nearPlayerId: 'a',
      nearHiddenHandSize: 5,
      nearLibrarySize: 50,
      farHandSize: 7,
      farLibrarySize: 45,
    });
  });

  it('does not treat a stale seat as seated', () => {
    expect(boardSeats([alice, bob], 'gone').nearPlayerId).toBe('a');
  });
});
