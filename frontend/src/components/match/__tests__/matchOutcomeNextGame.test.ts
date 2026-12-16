import { describe, expect, it } from 'vitest';
import { MatchStatus } from '@/types/enums';
import { matchOutcomeLine } from '../matchOutcome';
import { ALICE, BOB, FIRST_GAME, SECOND_GAME, sideboardingMatch } from './fixtures';

describe('matchOutcomeLine next game number', () => {
  it('names game 2 on the result screen of game 1 once game 2 exists', () => {
    const match = sideboardingMatch({
      status: MatchStatus.IN_GAME,
      games: [
        { gameNumber: 1, gameId: FIRST_GAME, finished: true, winnerId: BOB },
        { gameNumber: 2, gameId: SECOND_GAME, finished: false },
      ],
      currentGameId: SECOND_GAME,
    });

    expect(matchOutcomeLine(match, FIRST_GAME)).toBe(
      'The match goes on at Alice 0 - Bob 1. Sideboarding for game 2 comes next.',
    );
  });

  it('names game 3 on the result screen of game 2', () => {
    const match = sideboardingMatch({
      players: [
        { playerId: ALICE, name: 'Alice', wins: 1, deckSubmitted: false },
        { playerId: BOB, name: 'Bob', wins: 1, deckSubmitted: false },
      ],
      games: [
        { gameNumber: 1, gameId: FIRST_GAME, finished: true, winnerId: BOB },
        { gameNumber: 2, gameId: SECOND_GAME, finished: true, winnerId: ALICE },
      ],
      currentGameId: SECOND_GAME,
    });

    expect(matchOutcomeLine(match, SECOND_GAME)).toBe(
      'The match goes on at Alice 1 - Bob 1. Sideboarding for game 3 comes next.',
    );
  });
});
