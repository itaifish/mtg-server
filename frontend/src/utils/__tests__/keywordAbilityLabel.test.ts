import { describe, expect, it } from 'vitest';
import { activatedAbilityLabel } from '../keywordAbilityLabel';

const TYPECYCLING = '{1}, Discard this card: Search your library for a Mountain card, reveal it, put it into your hand, then shuffle';
const SUSPEND = '{2}{B}{B}, Exile this card: Suspend this card with three time counters on it';
const TRANSMUTE = '{1}{U}{U}, Discard this card: Search your library for a card with mana value 0, reveal it, put it into your hand, then shuffle';
const FETCH = '{T}, Pay 1 life, Sacrifice this permanent: Search your library for a Swamp or Forest card, put it onto the battlefield, then shuffle';
const CHANNEL = "{3}{U}, Discard this card: Return target artifact, creature, enchantment or planeswalker to its owner's hand";
const RELIC = "{1}, Exile this card: Exile each player's graveyard, then draw a card";

describe('activatedAbilityLabel', () => {
  it('names cycling and keeps the costs that are not mana', () => {
    expect(activatedAbilityLabel('Street Wraith', 'Pay 2 life, Discard this card: Draw a card', false))
      .toBe('Cycle Street Wraith: Pay 2 life');
  });

  it('leaves out a mana cost the button shows as symbols', () => {
    expect(activatedAbilityLabel('Striped Riverwinder', '{U}, Discard this card: Draw a card', true))
      .toBe('Cycle Striped Riverwinder');
  });

  it('keeps a mana cost the button does not show', () => {
    expect(activatedAbilityLabel('Striped Riverwinder', '{U}, Discard this card: Draw a card', false))
      .toBe('Cycle Striped Riverwinder: {U}');
  });

  it('says a typecycling ability searches the library', () => {
    expect(activatedAbilityLabel('Oliphaunt', TYPECYCLING, true))
      .toBe('Cycle Oliphaunt to search your library');
  });

  it('names suspend', () => {
    expect(activatedAbilityLabel('Living End', SUSPEND, true))
      .toBe('Suspend Living End');
  });

  it('keeps the tap symbol, which is not mana', () => {
    expect(activatedAbilityLabel('Verdant Catacombs', FETCH, false))
      .toBe(`Use Verdant Catacombs: ${FETCH}`);
  });

  it.each([
    ['Otawara, Soaring City', CHANNEL],
    ['Tolaria West', TRANSMUTE],
    ['Seasoned Cryomancer', '{3}{U}{U}, Exile this card: Draw two cards'],
    ['Relic of Progenitus', RELIC],
  ])('uses the plain label for %s, which has the cost of a keyword and another effect', (card, description) => {
    expect(activatedAbilityLabel(card, description, true)).toBe(`Use ${card}: ${description}`);
  });
});
