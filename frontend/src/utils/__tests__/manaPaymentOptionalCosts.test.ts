import { describe, expect, it } from 'vitest';
import { costWithOptionalCosts } from '../manaPayment';
import type { OptionalCost } from '@/types/models';

const TRAINER_COST = ['{1}', '{U}'];
const OFFSPRING: OptionalCost = {
  index: 0,
  label: 'Offspring',
  manaCost: ['{4}'],
  totalManaCost: ['{1}', '{U}', '{4}'],
};
const KICKER: OptionalCost = { index: 1, label: 'Kicker', manaCost: ['{W}'], totalManaCost: ['{1}', '{U}', '{W}'] };

describe('costWithOptionalCosts', () => {
  it('keeps the cost when no optional cost is chosen', () => {
    expect(costWithOptionalCosts(TRAINER_COST, [], true)).toEqual(TRAINER_COST);
  });

  it('takes the total the server listed for one cost on the mana cost', () => {
    const reducedTotal = { ...OFFSPRING, totalManaCost: ['{0}', '{U}', '{4}'] };
    expect(costWithOptionalCosts(['{U}'], [reducedTotal], true)).toEqual(['{0}', '{U}', '{4}']);
  });

  it('adds the mana of each cost after another cost, such as an alternative one', () => {
    expect(costWithOptionalCosts(['{R}'], [OFFSPRING], false)).toEqual(['{R}', '{4}']);
  });

  it('adds the mana of every cost when several are chosen', () => {
    expect(costWithOptionalCosts(TRAINER_COST, [OFFSPRING, KICKER], true)).toEqual(['{1}', '{U}', '{4}', '{W}']);
  });
});
