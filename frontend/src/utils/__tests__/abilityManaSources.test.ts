import { describe, expect, it } from 'vitest';
import type { AbilityCostInfo } from '@/types/models';
import { withoutManaOfSource } from '../abilityManaSources';
import { MAKE_CONSTRUCT, PASS, SAGA, tapForColorless, WASTES_A } from '@/components/game/__tests__/urzasSagaFixtures';

const ACTIONS = [PASS, tapForColorless(SAGA), tapForColorless(WASTES_A), MAKE_CONSTRUCT];
const SACRIFICE: AbilityCostInfo[] = [{ kind: 'SACRIFICE_SELF', description: 'Sacrifice this artifact' }];
const PAY_LIFE: AbilityCostInfo[] = [{ kind: 'PAY_LIFE', amount: 2, description: 'Pay 2 life' }];

describe('withoutManaOfSource', () => {
  it('leaves out the mana abilities of a source that its ability taps', () => {
    expect(withoutManaOfSource(MAKE_CONSTRUCT, ACTIONS)).toEqual([PASS, tapForColorless(WASTES_A), MAKE_CONSTRUCT]);
  });

  it('leaves out the mana abilities of a source that its ability sacrifices', () => {
    expect(withoutManaOfSource({ objectId: SAGA, costs: SACRIFICE }, ACTIONS)).not.toContainEqual(tapForColorless(SAGA));
  });

  it('keeps every action when the ability leaves its source untapped', () => {
    expect(withoutManaOfSource({ objectId: SAGA, costs: PAY_LIFE }, ACTIONS)).toBe(ACTIONS);
    expect(withoutManaOfSource({ objectId: SAGA }, ACTIONS)).toBe(ACTIONS);
  });

  it('keeps every action for a spell', () => {
    expect(withoutManaOfSource(null, ACTIONS)).toBe(ACTIONS);
  });
});
