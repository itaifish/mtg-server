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

  it('knows every card in the Eldrazi Tron deck', () => {
    const tron = PRESET_DECKS.find((deck) => deck.id === 'eldrazi-tron')!;
    const parsed = parseDeckText(tron.text);

    expect(cardsMissingFromRegistry([...parsed.main, ...parsed.sideboard])).toEqual([]);
  });

  it('still lists Boros cards the server does not have', () => {
    const boros = PRESET_DECKS.find((deck) => deck.id === 'boros-energy')!;
    const parsed = parseDeckText(boros.text);

    expect(cardsMissingFromRegistry([...parsed.main, ...parsed.sideboard])).toContain(
      'Ajani, Nacatl Pariah',
    );
  });
});
