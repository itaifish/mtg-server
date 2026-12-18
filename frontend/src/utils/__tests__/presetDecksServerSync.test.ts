import { describe, expect, it } from 'vitest';
import rustDecklists from '../../../../server/src/cards/tests_decklists.rs?raw';
import { parseDeckText } from '../decklist';
import { PRESET_DECKS } from '../presetDecks';
import type { DecklistEntry } from '@/types/models';

/** The prefix of the `_MAIN` and `_SIDEBOARD` constants of each preset in tests_decklists.rs. */
const RUST_DECK_BY_PRESET: Record<string, string> = {
  'boros-energy': 'BOROS',
  'eldrazi-tron': 'TRON',
  'pinnacle-affinity': 'AFFINITY',
  'rakdos-delirium': 'RAKDOS',
  'azorius-control': 'CONTROL',
  'izzet-prowess': 'PROWESS',
  'esper-blink': 'BLINK',
  'dimir-control': 'DIMIR',
  'ruby-storm': 'STORM',
  'amulet-titan': 'AMULET',
  'living-end': 'LIVING_END',
  'instant-reanimator': 'REANIMATOR',
  'domain-zoo': 'DOMAIN',
  'chord-toolbox': 'TOOLBOX',
  'esper-control': 'ESPER',
  'boros-ponza': 'PONZA',
  'allosaurus-combo': 'ALLOSAURUS',
  'landless-belcher': 'BELCHER',
  'gruul-valakut': 'VALAKUT',
  burn: 'BURN',
  'grixis-reanimator': 'GRIXIS',
  'eldrazi-aggro': 'ELDRAZI',
};

const RUST_LIST_END = '];';
const RUST_ENTRY = /\("((?:[^"\\]|\\.)*)", (\d+)\)/g;
const NOT_FOUND = -1;

/** The entries of one Rust list, or none when the file has no such constant. */
function rustList(deck: string, part: 'MAIN' | 'SIDEBOARD'): DecklistEntry[] {
  const start = rustDecklists.indexOf(`pub(crate) const ${deck}_${part}:`);
  if (start === NOT_FOUND) return [];
  const block = rustDecklists.slice(start);
  const list = block.slice(0, block.indexOf(RUST_LIST_END));
  return [...list.matchAll(RUST_ENTRY)].map((entry) => ({ cardName: entry[1], count: Number(entry[2]) }));
}

/** How many copies of each card a list has. The order of the lines is not part of a deck. */
function copies(entries: DecklistEntry[]): Record<string, number> {
  const counts: Record<string, number> = {};
  for (const { cardName, count } of entries) counts[cardName] = (counts[cardName] ?? 0) + count;
  return counts;
}

/** Every `_MAIN` constant in the Rust file, by its prefix. */
function rustDecks(): string[] {
  return [...rustDecklists.matchAll(/pub\(crate\) const ([A-Z_]+)_MAIN:/g)].map((match) => match[1]);
}

describe('the preset decks and the decks the server tests', () => {
  it('names a server deck for every preset', () => {
    expect(Object.keys(RUST_DECK_BY_PRESET)).toEqual(PRESET_DECKS.map((deck) => deck.id));
  });

  it('has a preset for every deck the server tests', () => {
    expect(Object.values(RUST_DECK_BY_PRESET).sort()).toEqual(rustDecks().sort());
  });

  describe.each(PRESET_DECKS.map((deck) => [deck.name, deck] as const))('%s', (_name, preset) => {
    const rustDeck = RUST_DECK_BY_PRESET[preset.id];
    const parsed = parseDeckText(preset.text);

    it('has the main deck the server tests', () => {
      const main = rustList(rustDeck, 'MAIN');

      expect(main).not.toHaveLength(0);
      expect(copies(parsed.main)).toEqual(copies(main));
    });

    it('has the sideboard the server tests', () => {
      const sideboard = rustList(rustDeck, 'SIDEBOARD');

      expect(sideboard).not.toHaveLength(0);
      expect(copies(parsed.sideboard)).toEqual(copies(sideboard));
    });
  });
});
