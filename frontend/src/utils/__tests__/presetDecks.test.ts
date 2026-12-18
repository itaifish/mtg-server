import { describe, expect, it } from 'vitest';
import { PRESET_DECKS } from '../presetDecks';
import { countCards, parseDeckText } from '../decklist';

const MAIN_DECK_SIZE = 60;
const SIDEBOARD_SIZE = 15;

describe('preset decks', () => {
  it('has the twenty-three Modern presets', () => {
    expect(PRESET_DECKS.map((deck) => deck.name)).toEqual([
      'Boros Energy (caquaa)',
      'Eldrazi Tron (Jumba)',
      'Pinnacle Affinity',
      'Rakdos Delirium',
      'Azorius Control',
      'Izzet Prowess',
      'Esper Blink',
      'Dimir Control',
      'Ruby Storm',
      'Amulet Titan',
      'Living End',
      'Instant Reanimator',
      'Domain Zoo',
      'Chord Toolbox',
      'Esper Control',
      'Boros Ponza',
      'Allosaurus Combo',
      'Landless Belcher',
      'Gruul Valakut',
      'Burn',
      'Grixis Reanimator',
      'Eldrazi Aggro',
      "Esper Goryo's",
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
});
