import { describe, expect, it } from 'vitest';
import { MatchLength, MatchStatus } from '@/types/enums';
import { matchOutcomeLine } from '../matchOutcome';
import { sideboardingMatch } from './fixtures';

const GAME_ID = 'game-1';

describe('matchOutcomeLine for a match that ended early', () => {
  it('says so when the winner has one win of a best of three', () => {
    const conceded = sideboardingMatch({
      length: MatchLength.BEST_OF_THREE,
      status: MatchStatus.FINISHED,
      winnerId: 'bob',
      players: [
        { playerId: 'alice', name: 'Alice', wins: 1, deckSubmitted: true },
        { playerId: 'bob', name: 'Bob', wins: 1, deckSubmitted: true },
      ],
    });

    expect(matchOutcomeLine(conceded, GAME_ID)).toBe('Bob wins the match, which ended early at Alice 1 - Bob 1.');
  });

  it('keeps the plain line for a best of one won by its one game', () => {
    const won = sideboardingMatch({
      length: MatchLength.BEST_OF_ONE,
      status: MatchStatus.FINISHED,
      winnerId: 'bob',
      players: [
        { playerId: 'alice', name: 'Alice', wins: 0, deckSubmitted: true },
        { playerId: 'bob', name: 'Bob', wins: 1, deckSubmitted: true },
      ],
    });

    expect(matchOutcomeLine(won, GAME_ID)).toBe('Bob wins the match: Alice 0 - Bob 1.');
  });
});
