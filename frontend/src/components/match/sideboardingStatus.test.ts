import { describe, expect, it } from 'vitest';
import { MatchLength, MatchStatus, PlayOrDraw } from '@/types/enums';
import type { MatchView } from '@/types/api';
import { ALICE, BOB, sideboardingMatch } from './__tests__/fixtures';
import { lastGameResult, nextGameBlockers } from './sideboardingStatus';

function matchWith(overrides: Partial<MatchView> = {}): MatchView {
  return sideboardingMatch({ length: MatchLength.BEST_OF_THREE, status: MatchStatus.SIDEBOARDING, ...overrides });
}

describe('lastGameResult', () => {
  it('names the winner and the score', () => {
    expect(lastGameResult(matchWith(), ALICE)).toBe('Bob won game 1. The match stands at Alice 0 - Bob 1.');
    expect(lastGameResult(matchWith(), BOB)).toBe('You won game 1. The match stands at Alice 0 - Bob 1.');
  });

  it('says when the game was a draw', () => {
    const drawn = matchWith({
      games: [{ gameNumber: 1, gameId: 'g', finished: true }],
      players: [
        { playerId: ALICE, name: 'Alice', wins: 0, deckSubmitted: false },
        { playerId: BOB, name: 'Bob', wins: 0, deckSubmitted: false },
      ],
    });

    expect(lastGameResult(drawn, ALICE)).toBe('Game 1 was a draw. The match stands at Alice 0 - Bob 0.');
  });

  it('is null before a game has finished', () => {
    expect(lastGameResult(matchWith({ games: [] }), ALICE)).toBeNull();
  });
});

describe('nextGameBlockers', () => {
  it('lists both decks and the play or draw choice', () => {
    expect(nextGameBlockers(matchWith(), ALICE)).toEqual([
      'you submit your deck',
      'Bob submits a deck',
      'you choose play or draw',
    ]);
  });

  it('lists only the opponent when this player has submitted and chosen', () => {
    const ready = matchWith({
      playOrDraw: PlayOrDraw.PLAY,
      players: [
        { playerId: ALICE, name: 'Alice', wins: 0, deckSubmitted: true },
        { playerId: BOB, name: 'Bob', wins: 1, deckSubmitted: false },
      ],
    });

    expect(nextGameBlockers(ready, ALICE)).toEqual(['Bob submits a deck']);
  });

  it('is empty once everything is in', () => {
    const ready = matchWith({
      playOrDraw: PlayOrDraw.DRAW,
      players: [
        { playerId: ALICE, name: 'Alice', wins: 0, deckSubmitted: true },
        { playerId: BOB, name: 'Bob', wins: 1, deckSubmitted: true },
      ],
    });

    expect(nextGameBlockers(ready, ALICE)).toEqual([]);
  });
});
