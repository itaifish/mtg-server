import { describe, expect, it } from 'vitest';
import { makeAffordabilityCheck } from '../affordability';
import { canOnlyPass } from '../idleAutoPass';
import { LegalActionType } from '@/types/enums';
import type { LegalAction, ManaPoolInfo } from '@/types/models';

type PoolAmounts = Partial<Record<keyof ManaPoolInfo, number>>;

const SACRED_FOUNDRY = 10;
const MOUNTAIN = 11;
const OCELOT_PRIDE = 20;

function pool(amounts: PoolAmounts = {}): ManaPoolInfo {
  const slot = (key: keyof ManaPoolInfo) => ({ unrestricted: amounts[key] ?? 0 });
  return {
    white: slot('white'),
    blue: slot('blue'),
    black: slot('black'),
    red: slot('red'),
    green: slot('green'),
    colorless: slot('colorless'),
  };
}

function manaAbility(objectId: number, produced: PoolAmounts, abilityIndex = 0): LegalAction {
  return { actionType: LegalActionType.ACTIVATE_MANA_ABILITY, objectId, abilityIndex, manaProduced: pool(produced) };
}

/** Sacred Foundry as the server lists it: the red ability first, then the white one. */
const sacredFoundry = [
  manaAbility(SACRED_FOUNDRY, { red: 1 }, 0),
  manaAbility(SACRED_FOUNDRY, { white: 1 }, 1),
];

describe('makeAffordabilityCheck with a land that taps for two colors', () => {
  it('pays a white cost with the second ability of the land', () => {
    const isAffordable = makeAffordabilityCheck(pool(), sacredFoundry);

    expect(isAffordable(['{W}'])).toBe(true);
    expect(isAffordable(['{R}'])).toBe(true);
  });

  it('counts the land once', () => {
    const isAffordable = makeAffordabilityCheck(pool(), sacredFoundry);

    expect(isAffordable(['{R}', '{W}'])).toBe(false);
    expect(isAffordable(['{1}', '{W}'])).toBe(false);
  });

  it('pays two colors with the land and a basic land', () => {
    const isAffordable = makeAffordabilityCheck(pool(), [...sacredFoundry, manaAbility(MOUNTAIN, { red: 1 })]);

    expect(isAffordable(['{R}', '{W}'])).toBe(true);
    expect(isAffordable(['{W}', '{W}'])).toBe(false);
  });

  it('pays from the pool alone when no source is left', () => {
    const isAffordable = makeAffordabilityCheck(pool({ white: 1 }), []);

    expect(isAffordable(['{W}'])).toBe(true);
    expect(isAffordable(['{R}'])).toBe(false);
  });

  it('keeps "Skip idle steps" from passing over a white spell', () => {
    const actions: LegalAction[] = [
      { actionType: LegalActionType.PASS_PRIORITY },
      { actionType: LegalActionType.CAST_SPELL, objectId: OCELOT_PRIDE, manaCost: ['{W}'] },
      ...sacredFoundry,
    ];

    expect(canOnlyPass(actions, makeAffordabilityCheck(pool(), actions))).toBe(false);
  });
});
