import { describe, expect, it } from 'vitest';
import { makeAffordabilityCheck } from '../affordability';
import { canOnlyPass } from '../idleAutoPass';
import {
  colorlessPool, MAKE_CONSTRUCT, PASS, SAGA, tapForColorless, WASTES_A, WASTES_B,
} from '@/components/game/__tests__/urzasSagaFixtures';

describe('canOnlyPass with an ability that taps its source', () => {
  it("passes when Urza's Saga and one land are all the mana for its {2}, {T} ability", () => {
    const actions = [PASS, tapForColorless(SAGA), tapForColorless(WASTES_A), MAKE_CONSTRUCT];

    expect(canOnlyPass(actions, makeAffordabilityCheck(colorlessPool(0), actions))).toBe(true);
  });

  it('stops when two other lands pay for the ability', () => {
    const actions = [PASS, tapForColorless(SAGA), tapForColorless(WASTES_A), tapForColorless(WASTES_B), MAKE_CONSTRUCT];

    expect(canOnlyPass(actions, makeAffordabilityCheck(colorlessPool(0), actions))).toBe(false);
  });
});
