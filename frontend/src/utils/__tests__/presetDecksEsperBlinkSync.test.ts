import { describe, expect, it } from 'vitest';
import rustDecklists from '../../../../server/src/cards/tests_decklists.rs?raw';
import { parseDeckText } from '../decklist';
import { PRESET_DECKS } from '../presetDecks';
import type { DecklistEntry } from '@/types/models';

const ESPER_BLINK_ID = 'esper-blink';
const RUST_MAIN = 'pub(crate) const BLINK_MAIN';
const RUST_SIDEBOARD = 'pub(crate) const BLINK_SIDEBOARD';
const RUST_LIST_END = '];';
const RUST_ENTRY = /\("((?:[^"\\]|\\.)*)", (\d+)\)/g;

function rustList(start: string): DecklistEntry[] {
  const block = rustDecklists.slice(rustDecklists.indexOf(start));
  const list = block.slice(0, block.indexOf(RUST_LIST_END));
  return [...list.matchAll(RUST_ENTRY)].map((entry) => ({ cardName: entry[1], count: Number(entry[2]) }));
}

describe('the Esper Blink preset', () => {
  const preset = PRESET_DECKS.find((deck) => deck.id === ESPER_BLINK_ID);
  const parsed = parseDeckText(preset?.text ?? '');

  it('has the main deck the server tests', () => {
    expect(rustList(RUST_MAIN)).not.toHaveLength(0);
    expect(parsed.main).toEqual(rustList(RUST_MAIN));
  });

  it('has the sideboard the server tests', () => {
    expect(rustList(RUST_SIDEBOARD)).not.toHaveLength(0);
    expect(parsed.sideboard).toEqual(rustList(RUST_SIDEBOARD));
  });
});
