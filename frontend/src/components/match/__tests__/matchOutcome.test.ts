import { describe, expect, it } from 'vitest';
import { MatchStatus } from '@/types/enums';
import { matchAllowsRematch, matchOutcomeLine } from '../matchOutcome';
import { sideboardingMatch } from './fixtures';

describe('matchOutcomeLine', () => {
  it('is null until the match has recorded the game result', () => {
    const match = sideboardingMatch({ games: [] });

    expect(matchOutcomeLine(match, 'game-1')).toBeNull();
  });

  it('says the match goes on and sideboarding comes next', () => {
    expect(matchOutcomeLine(sideboardingMatch(), 'game-1')).toBe(
      'The match goes on at Alice 0 - Bob 1. Sideboarding for game 2 comes next.',
    );
  });

  it('names the match winner', () => {
    const finished = sideboardingMatch({
      status: MatchStatus.FINISHED,
      winnerId: 'alice',
      players: [
        { playerId: 'alice', name: 'Alice', wins: 2, deckSubmitted: true },
        { playerId: 'bob', name: 'Bob', wins: 1, deckSubmitted: true },
      ],
    });

    expect(matchOutcomeLine(finished, 'game-1')).toBe('Alice wins the match: Alice 2 - Bob 1.');
  });
});

describe('matchAllowsRematch', () => {
  it('allows a rematch outside a match and after a match, not between games', () => {
    expect(matchAllowsRematch(null)).toBe(true);
    expect(matchAllowsRematch(sideboardingMatch())).toBe(false);
    expect(matchAllowsRematch(sideboardingMatch({ status: MatchStatus.FINISHED }))).toBe(true);
  });
});
