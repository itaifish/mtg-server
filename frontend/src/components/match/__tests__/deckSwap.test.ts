import { describe, expect, it } from 'vitest';
import { cardCount, deckProblem, moveCard } from '../deckSwap';
import { testDeck } from './fixtures';

describe('moveCard', () => {
  it('moves one copy from the main deck to the sideboard', () => {
    const deck = moveCard(testDeck(), 'Lightning Bolt', 'decklist');

    expect(deck.decklist).toContainEqual({ cardName: 'Lightning Bolt', count: 3 });
    expect(deck.sideboard).toContainEqual({ cardName: 'Lightning Bolt', count: 1 });
  });

  it('drops an entry whose last copy moves', () => {
    let deck = testDeck();
    for (let i = 0; i < 3; i++) deck = moveCard(deck, 'High Noon', 'sideboard');

    expect(deck.sideboard).toEqual([]);
    expect(deck.decklist).toContainEqual({ cardName: 'High Noon', count: 3 });
  });

  it('keeps the total card count', () => {
    const before = testDeck();
    const after = moveCard(before, 'Mountain', 'decklist');

    expect(cardCount(after.decklist) + cardCount(after.sideboard)).toBe(
      cardCount(before.decklist) + cardCount(before.sideboard),
    );
  });

  it('leaves the deck alone for a card that is not in that part', () => {
    const deck = testDeck();

    expect(moveCard(deck, 'High Noon', 'decklist')).toBe(deck);
  });
});

describe('deckProblem', () => {
  it('accepts a 60-card main deck', () => {
    expect(deckProblem(testDeck())).toBeNull();
  });

  it('names a main deck under 60 cards', () => {
    expect(deckProblem(moveCard(testDeck(), 'Mountain', 'decklist'))).toMatch(/at least 60 cards and has 59/);
  });

  it('names a sideboard over 15 cards', () => {
    const deck = { ...testDeck(), sideboard: [{ cardName: 'High Noon', count: 16 }] };

    expect(deckProblem(deck)).toMatch(/at most 15 cards and has 16/);
  });
});
