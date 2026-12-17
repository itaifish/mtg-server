import { describe, expect, it } from 'vitest';
import { abilityPurposeFor } from '../castPurpose';
import type { CardOracle } from '../useCardOracle';

const ELDRAZI_TYPE_LINE = 'Creature \u2014 Eldrazi';
const CREATURE = { cardTypes: ['Creature'] };

function oracle(typeLine: string, manaCost: string, oracleText = ''): CardOracle {
  return { name: 'Card', typeLine, oracleText, manaCost };
}

describe('abilityPurposeFor', () => {
  it('is never a creature spell', () => {
    expect(abilityPurposeFor(CREATURE, oracle('Creature \u2014 Treefolk', '{5}{G}')).isCreatureSpell).toBe(false);
  });

  it('names a colorless Eldrazi permanent, whose mana cost only the card data lists', () => {
    expect(abilityPurposeFor(CREATURE, oracle(ELDRAZI_TYPE_LINE, '{5}{C}'))).toEqual({
      isCreatureSpell: false,
      isColorlessEldrazi: true,
      isLegendarySpell: false,
      isLandAbility: false,
    });
  });

  it('does not name a colored Eldrazi permanent', () => {
    expect(abilityPurposeFor(CREATURE, oracle(ELDRAZI_TYPE_LINE, '{2}{W}')).isColorlessEldrazi).toBe(false);
  });

  it('names a colored Eldrazi permanent with devoid', () => {
    expect(abilityPurposeFor(CREATURE, oracle(ELDRAZI_TYPE_LINE, '{2}{R}', 'Devoid')).isColorlessEldrazi).toBe(true);
  });

  it('names a colorless Eldrazi card in hand by the mana cost of the game state', () => {
    const inHand = { ...CREATURE, manaCost: ['{5}', '{C}'] };

    expect(abilityPurposeFor(inHand, oracle(ELDRAZI_TYPE_LINE, '{5}{C}')).isColorlessEldrazi).toBe(true);
  });

  it('names nothing until the card data loads, or for an object the client does not see', () => {
    expect(abilityPurposeFor(CREATURE, null).isColorlessEldrazi).toBe(false);
    expect(abilityPurposeFor(undefined, oracle(ELDRAZI_TYPE_LINE, '{5}{C}')).isColorlessEldrazi).toBe(false);
  });
});
