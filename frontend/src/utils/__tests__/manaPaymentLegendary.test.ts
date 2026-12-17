import { describe, expect, it } from 'vitest';
import { canPayManaCost, nextManaAbilityToTap } from '../manaPayment';
import type { SpendPurpose } from '../manaPayment';
import { LegalActionType } from '@/types/enums';
import { ManaRestriction } from '@/types/models';
import type { LegalAction, ManaPoolInfo } from '@/types/models';

const LEGENDARY: SpendPurpose = {
  isCreatureSpell: true,
  isColorlessEldrazi: false,
  isLegendarySpell: true,
  isLandAbility: false,
};
const PLAIN: SpendPurpose = { ...LEGENDARY, isLegendarySpell: false, isLandAbility: false };

const GREEN_ONLY = {
  unrestricted: 0,
  restricted: [{ amount: 1, restriction: ManaRestriction.LEGENDARY_SPELL }],
};

function pool(green: { unrestricted: number; restricted?: { amount: number; restriction: string }[] }): ManaPoolInfo {
  return {
    white: { unrestricted: 0 },
    blue: { unrestricted: 0 },
    black: { unrestricted: 0 },
    red: { unrestricted: 0 },
    green,
    colorless: { unrestricted: 0 },
  };
}

const HALFLING: LegalAction = {
  actionType: LegalActionType.ACTIVATE_MANA_ABILITY,
  objectId: 7,
  abilityIndex: 1,
  costs: [{ kind: 'TAP', description: 'Tap this creature' }],
  manaProduced: pool(GREEN_ONLY),
};

describe('LegendarySpell restricted mana', () => {
  it('pays for a legendary spell', () => {
    expect(canPayManaCost(['{G}'], pool(GREEN_ONLY), { purpose: LEGENDARY })).toBe(true);
  });

  it('does not pay for a nonlegendary spell or an activated ability', () => {
    expect(canPayManaCost(['{G}'], pool(GREEN_ONLY), { purpose: PLAIN })).toBe(false);
    expect(canPayManaCost(['{G}'], pool(GREEN_ONLY), {
      purpose: { isCreatureSpell: false, isColorlessEldrazi: false, isLegendarySpell: false, isLandAbility: false },
    })).toBe(false);
  });

  it('taps Delighted Halfling for a legendary spell', () => {
    expect(nextManaAbilityToTap(['{G}'], pool({ unrestricted: 0 }), [HALFLING], { purpose: LEGENDARY })).toBe(HALFLING);
  });

  it('does not tap Delighted Halfling for a nonlegendary spell', () => {
    expect(nextManaAbilityToTap(['{G}'], pool({ unrestricted: 0 }), [HALFLING], { purpose: PLAIN })).toBeUndefined();
  });
});

