import { describe, expect, it } from 'vitest';
import { activatedAbilityLabel } from '../keywordAbilityLabel';

describe('activatedAbilityLabel', () => {
  it('names cycling and keeps the costs that are not mana', () => {
    expect(activatedAbilityLabel('Street Wraith', 'Pay 2 life, Discard this card: DrawCards', false))
      .toBe('Cycle Street Wraith: Pay 2 life');
  });

  it('leaves out a mana cost the button shows as symbols', () => {
    expect(activatedAbilityLabel('Striped Riverwinder', '{U}, Discard this card: Draw cards', true))
      .toBe('Cycle Striped Riverwinder');
  });

  it('keeps a mana cost the button does not show', () => {
    expect(activatedAbilityLabel('Striped Riverwinder', '{U}, Discard this card: DrawCards', false))
      .toBe('Cycle Striped Riverwinder: {U}');
  });

  it('says a typecycling ability searches the library', () => {
    expect(activatedAbilityLabel('Oliphaunt', '{1}, Discard this card: SearchLibrary', true))
      .toBe('Cycle Oliphaunt to search your library');
  });

  it('names suspend', () => {
    expect(activatedAbilityLabel('Living End', '{2}{B}{B}, Exile this card: Suspend', true))
      .toBe('Suspend Living End');
  });

  it('keeps the tap symbol, which is not mana', () => {
    expect(activatedAbilityLabel('Misty Rainforest', '{T}, Pay 1 life, Sacrifice this permanent: SearchLibrary', false))
      .toBe('Use Misty Rainforest: {T}, Pay 1 life, Sacrifice this permanent: Search library');
  });

  it('uses the plain label when the discard effect is not cycling', () => {
    expect(activatedAbilityLabel('Hollow One', 'Discard this card: GainLife', false))
      .toBe('Use Hollow One: Discard this card: Gain life');
  });
});
