import { MatchLength, MatchStatus } from '@/types/enums';
import type { MatchDeck, MatchView } from '@/types/api';

export const ALICE = 'alice';
export const BOB = 'bob';
export const FIRST_GAME = 'game-1';
export const SECOND_GAME = 'game-2';

/** A 60-card main deck and a 3-card sideboard. */
export function testDeck(): MatchDeck {
  return {
    decklist: [
      { cardName: 'Lightning Bolt', count: 4 },
      { cardName: 'Mountain', count: 56 },
    ],
    sideboard: [{ cardName: 'High Noon', count: 3 }],
  };
}

/** Bob won game 1, so Alice chooses play or draw. */
export function sideboardingMatch(overrides: Partial<MatchView> = {}): MatchView {
  return {
    matchId: 'match',
    length: MatchLength.BEST_OF_THREE,
    status: MatchStatus.SIDEBOARDING,
    players: [
      { playerId: ALICE, name: 'Alice', wins: 0, deckSubmitted: false },
      { playerId: BOB, name: 'Bob', wins: 1, deckSubmitted: false },
    ],
    games: [{ gameNumber: 1, gameId: FIRST_GAME, finished: true, winnerId: BOB }],
    currentGameId: FIRST_GAME,
    playOrderChooser: ALICE,
    yourDeck: testDeck(),
    ...overrides,
  };
}
