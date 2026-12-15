import { describe, expect, it } from 'vitest';
import { countCards, parseDeckText, parseMainDeck } from '../decklist';

describe('deck list parsing', () => {
  it('reads counts and card names', () => {
    expect(parseMainDeck('4 Lightning Bolt\n2 Mountain')).toEqual([
      { count: 4, cardName: 'Lightning Bolt' },
      { count: 2, cardName: 'Mountain' },
    ]);
  });

  it('puts entries after a Sideboard line in the sideboard', () => {
    const deck = parseDeckText('4 Lightning Bolt\nSideboard\n2 Rest in Peace');

    expect(deck.main).toEqual([{ count: 4, cardName: 'Lightning Bolt' }]);
    expect(deck.sideboard).toEqual([{ count: 2, cardName: 'Rest in Peace' }]);
  });

  it('accepts a Sideboard line with a colon', () => {
    const deck = parseDeckText('4 Mountain\nSideboard:\n1 Plains');

    expect(deck.main).toEqual([{ count: 4, cardName: 'Mountain' }]);
    expect(deck.sideboard).toEqual([{ count: 1, cardName: 'Plains' }]);
  });

  it('skips blank lines and lines without a count', () => {
    expect(parseMainDeck('\n// comment\n4 Lightning Bolt\n')).toEqual([
      { count: 4, cardName: 'Lightning Bolt' },
    ]);
  });

  it('counts cards in a section', () => {
    expect(countCards([{ count: 4, cardName: 'Lightning Bolt' }, { count: 20, cardName: 'Mountain' }])).toBe(24);
  });
});
