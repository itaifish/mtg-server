import { describe, expect, it } from 'vitest';
import { hasRestrictedMana, spendPurposeFor } from '../castPurpose';
import { EMPTY_POOL } from '../ManaPoolDisplay';
import { ManaRestriction } from '@/types/models';
import type { CardOracle } from '../useCardOracle';

function oracle(typeLine: string, oracleText = ''): CardOracle {
  return { name: 'Card', typeLine, oracleText };
}

const SEER = { cardTypes: ['Creature'], manaCost: ['{3}', '{C}'] };
const ELDRAZI_TYPE_LINE = 'Creature \u2014 Eldrazi';

describe('spendPurposeFor', () => {
  it('marks a colorless Eldrazi creature spell', () => {
    expect(spendPurposeFor(SEER, oracle(ELDRAZI_TYPE_LINE))).toEqual({
      isCreatureSpell: true,
      isColorlessEldrazi: true,
      isLegendarySpell: false,
      isLandAbility: false,
    });
  });

  it('marks a spell with the legendary supertype', () => {
    const kaito = { cardTypes: ['Planeswalker'], manaCost: ['{2}', '{U}'] };

    expect(spendPurposeFor(kaito, oracle('Legendary Planeswalker \u2014 Kaito'))).toEqual({
      isCreatureSpell: false,
      isColorlessEldrazi: false,
      isLegendarySpell: true,
      isLandAbility: false,
    });
  });

  it('treats a spell as not legendary until its card text loads', () => {
    expect(spendPurposeFor(SEER, null).isLegendarySpell).toBe(false);
  });

  it('does not mark a colored Eldrazi', () => {
    const colored = { cardTypes: ['Creature'], manaCost: ['{3}', '{G}'] };

    expect(spendPurposeFor(colored, oracle('Creature \u2014 Eldrazi Drone')).isColorlessEldrazi).toBe(false);
  });

  it('marks an Eldrazi with devoid as colorless whatever its cost', () => {
    const devoid = { cardTypes: ['Creature'], manaCost: ['{1}', '{R}'] };

    expect(spendPurposeFor(devoid, oracle('Creature \u2014 Eldrazi Drone', 'Devoid')).isColorlessEldrazi).toBe(true);
  });

  it('does not mark a colorless spell that is not an Eldrazi', () => {
    const chalice = { cardTypes: ['Artifact'], manaCost: ['{X}', '{X}'] };

    expect(spendPurposeFor(chalice, oracle('Artifact'))).toEqual({
      isCreatureSpell: false,
      isColorlessEldrazi: false,
      isLegendarySpell: false,
      isLandAbility: false,
    });
  });

  it('treats a spell as not Eldrazi until its card text loads', () => {
    expect(spendPurposeFor(SEER, null).isColorlessEldrazi).toBe(false);
    expect(spendPurposeFor(undefined, oracle(ELDRAZI_TYPE_LINE)).isCreatureSpell).toBe(false);
  });
});

describe('hasRestrictedMana', () => {
  it('finds restricted mana in any slot', () => {
    expect(hasRestrictedMana(EMPTY_POOL)).toBe(false);
    expect(hasRestrictedMana(undefined)).toBe(false);
    expect(hasRestrictedMana({
      ...EMPTY_POOL,
      colorless: { unrestricted: 0, restricted: [{ amount: 2, restriction: ManaRestriction.ELDRAZI_SPELL_OR_ABILITY }] },
    })).toBe(true);
  });
});
