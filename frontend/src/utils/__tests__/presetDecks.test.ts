import { describe, expect, it } from 'vitest';
import { PRESET_DECKS } from '../presetDecks';
import { countCards, parseDeckText } from '../decklist';
import { cardsMissingFromRegistry } from '../registryCardNames';

const MAIN_DECK_SIZE = 60;
const SIDEBOARD_SIZE = 15;

describe('preset decks', () => {
  it('has the two frozen Modern decks', () => {
    expect(PRESET_DECKS.map((deck) => deck.name)).toEqual([
      'Boros Energy (caquaa)',
      'Eldrazi Tron (Jumba)',
    ]);
  });

  it.each(PRESET_DECKS.map((deck) => [deck.name, deck] as const))(
    '%s has 60 main deck cards and 15 sideboard cards',
    (_name, deck) => {
      const parsed = parseDeckText(deck.text);

      expect(countCards(parsed.main)).toBe(MAIN_DECK_SIZE);
      expect(countCards(parsed.sideboard)).toBe(SIDEBOARD_SIZE);
    },
  );

  it.each(PRESET_DECKS.map((deck) => [deck.name, deck] as const))(
    'the server knows every card in %s, sideboard included',
    (_name, deck) => {
      const parsed = parseDeckText(deck.text);

      expect(cardsMissingFromRegistry([...parsed.main, ...parsed.sideboard])).toEqual([]);
    },
  );
});
