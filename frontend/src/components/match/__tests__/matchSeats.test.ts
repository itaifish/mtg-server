import { afterEach, describe, expect, it } from 'vitest';
import { forgetAllPlayerTokens, playerTokenFor, rememberPlayerToken } from '@/api/playerTokens';
import { MatchStatus } from '@/types/enums';
import { adoptMatchSeat } from '../matchSeats';
import { ALICE, FIRST_GAME, SECOND_GAME, sideboardingMatch } from './fixtures';

const TOKEN = 'alice-token';

function secondGameMatch() {
  return sideboardingMatch({
    status: MatchStatus.IN_GAME,
    currentGameId: SECOND_GAME,
    games: [
      { gameNumber: 1, gameId: FIRST_GAME, finished: true, winnerId: 'bob' },
      { gameNumber: 2, gameId: SECOND_GAME, finished: false },
    ],
  });
}

describe('adoptMatchSeat', () => {
  afterEach(() => forgetAllPlayerTokens());

  it('carries the seat from game 1 into the current game', () => {
    rememberPlayerToken(FIRST_GAME, ALICE, TOKEN);

    expect(adoptMatchSeat(secondGameMatch())).toBe(ALICE);
    expect(playerTokenFor(SECOND_GAME, ALICE)).toBe(TOKEN);
  });

  it('finds no seat for a spectator', () => {
    expect(adoptMatchSeat(secondGameMatch())).toBeNull();
    expect(playerTokenFor(SECOND_GAME, ALICE)).toBeUndefined();
  });
});
