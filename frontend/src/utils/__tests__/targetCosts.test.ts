import { describe, expect, it } from 'vitest';
import { LegalActionType } from '@/types/enums';
import type { LegalAction, TargetCost } from '@/types/models';
import { canOnlyPass } from '../idleAutoPass';
import { possibleCosts } from '../manaPayment';

const FULL_COST = ['{2}', '{U}'];
const LOWER_COST = ['{0}', '{U}'];
const BLUE_SPELL_COST: TargetCost = { targets: [{ object: { objectId: 51 } }], manaCost: LOWER_COST };

const PASS: LegalAction = { actionType: LegalActionType.PASS_PRIORITY };
const DISPUTE: LegalAction = {
  actionType: LegalActionType.CAST_SPELL,
  objectId: 12,
  manaCost: FULL_COST,
  targetCosts: [BLUE_SPELL_COST],
};

const paysOnly = (affordable: string[]) => (manaCost: readonly string[]) => (
  manaCost.join() === affordable.join()
);

describe('possibleCosts', () => {
  it('is the listed cost alone without target costs', () => {
    expect(possibleCosts(FULL_COST)).toEqual([FULL_COST]);
  });

  it('lists the listed cost first and then each target cost', () => {
    expect(possibleCosts(FULL_COST, [BLUE_SPELL_COST])).toEqual([FULL_COST, LOWER_COST]);
  });
});

describe('canOnlyPass with a cost that depends on the targets', () => {
  it('is false when the player can pay only the lower cost', () => {
    expect(canOnlyPass([PASS, DISPUTE], paysOnly(LOWER_COST))).toBe(false);
  });

  it('is true when the player can pay neither cost', () => {
    expect(canOnlyPass([PASS, DISPUTE], () => false)).toBe(true);
  });
});
