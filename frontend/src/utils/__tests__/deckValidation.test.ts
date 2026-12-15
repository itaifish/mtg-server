import { describe, expect, it } from 'vitest';
import { parseDeckText } from '../decklist';
import { modernDeckProblems } from '../deckValidation';
import { PRESET_DECKS } from '../presetDecks';

describe('modernDeckProblems', () => {
  it.each(PRESET_DECKS.map((preset) => [preset.id, preset.text]))('accepts the %s preset', (_id, text) => {
    expect(modernDeckProblems(parseDeckText(text))).toEqual([]);
  });

  it.each([
    ['59 Mountain', 'a Modern main deck needs at least 60 cards, and this one has 59'],
    [
      '55 Mountain\n5 Lightning Bolt',
      'Lightning Bolt: a Modern deck can have at most 4 copies of a card other than a basic land, counting the sideboard, and this one has 5',
    ],
    [
      '57 Mountain\n3 Lightning Bolt\nSideboard\n2 Lightning Bolt',
      'Lightning Bolt: a Modern deck can have at most 4 copies of a card other than a basic land, counting the sideboard, and this one has 5',
    ],
    ['59 Mountain\n1 Simian Spirit Guide', 'Simian Spirit Guide is banned in Modern'],
    ['60 Mountain\nSideboard\n16 Plains', 'a Modern sideboard can have at most 15 cards, and this one has 16'],
  ])('rejects %j', (text, problem) => {
    expect(modernDeckProblems(parseDeckText(text))).toEqual([problem]);
  });

  it('lets a deck run any number of basic lands', () => {
    expect(modernDeckProblems(parseDeckText('40 Mountain\n20 Wastes\nSideboard\n15 Plains'))).toEqual([]);
  });

  it('lists every broken rule', () => {
    expect(modernDeckProblems(parseDeckText('5 Lightning Bolt\n1 Ponder'))).toHaveLength(3);
  });
});
