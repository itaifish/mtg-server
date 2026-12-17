import { describe, expect, it } from 'vitest';
import { buildManaPayment, canPayManaCost, nextManaAbilityToTap } from '../manaPayment';
import { abilityPurposeFor, spendPurposeFor } from '@/components/game/castPurpose';
import { LegalActionType, ManaType } from '@/types/enums';
import { ManaRestriction } from '@/types/models';
import type { LegalAction, ManaPoolInfo } from '@/types/models';

const NO_MANA = { unrestricted: 0 };
const CITADEL_MANA = 2;
const CITADEL = 7;
/** Field of Ruin's "{2}, {T}, Sacrifice this land: Destroy target nonbasic land an opponent controls." */
const FIELD_OF_RUIN_COST = ['{2}'];
const FIELD_OF_RUIN = { cardTypes: ['Land'] };
const CREATURE = { cardTypes: ['Creature'], manaCost: ['{1}', '{R}'] };
/** Dryad Arbor, a land creature card. */
const DRYAD_ARBOR = { cardTypes: ['Land', 'Creature'] };

function citadelPool(): ManaPoolInfo {
  return {
    white: NO_MANA, blue: NO_MANA, black: NO_MANA, green: NO_MANA, colorless: NO_MANA,
    red: { unrestricted: 0, restricted: [{ amount: CITADEL_MANA, restriction: ManaRestriction.LAND_ABILITY }] },
  };
}

function emptyPool(): ManaPoolInfo {
  return { white: NO_MANA, blue: NO_MANA, black: NO_MANA, red: NO_MANA, green: NO_MANA, colorless: NO_MANA };
}

const CITADEL_ABILITY: LegalAction = {
  actionType: LegalActionType.ACTIVATE_MANA_ABILITY,
  objectId: CITADEL,
  abilityIndex: 1,
  manaProduced: citadelPool(),
};

describe('Sunken Citadel mana (CR 106.6)', () => {
  it('names an ability of a land, and no spell', () => {
    expect(abilityPurposeFor(FIELD_OF_RUIN, null).isLandAbility).toBe(true);
    expect(abilityPurposeFor(CREATURE, null).isLandAbility).toBe(false);
    expect(spendPurposeFor(DRYAD_ARBOR, null).isLandAbility).toBe(false);
  });

  it('pays for an ability of a land from the pool', () => {
    const purpose = abilityPurposeFor(FIELD_OF_RUIN, null);

    expect(canPayManaCost(FIELD_OF_RUIN_COST, citadelPool(), { purpose })).toBe(true);
    expect(buildManaPayment(FIELD_OF_RUIN_COST, citadelPool(), { purpose })).toEqual([
      { paidWith: [ManaType.RED, ManaType.RED] },
    ]);
  });

  it('taps Sunken Citadel to pay for an ability of a land', () => {
    const purpose = abilityPurposeFor(FIELD_OF_RUIN, null);

    expect(nextManaAbilityToTap(FIELD_OF_RUIN_COST, emptyPool(), [CITADEL_ABILITY], { purpose })).toBe(CITADEL_ABILITY);
  });

  it('pays for no spell and no ability of a nonland', () => {
    const spell = spendPurposeFor(CREATURE, null);
    const creatureAbility = abilityPurposeFor(CREATURE, null);

    expect(canPayManaCost(['{2}'], citadelPool(), { purpose: spell })).toBe(false);
    expect(canPayManaCost(['{2}'], citadelPool(), { purpose: creatureAbility })).toBe(false);
    expect(nextManaAbilityToTap(['{2}'], emptyPool(), [CITADEL_ABILITY], { purpose: spell })).toBeUndefined();
  });
});
