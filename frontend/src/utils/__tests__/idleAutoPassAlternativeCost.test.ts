import { describe, expect, it } from 'vitest';
import { CastWay, LegalActionType } from '@/types/enums';
import type { LegalAction } from '@/types/models';
import { canOnlyPass } from '../idleAutoPass';

const WARP_COST = ['{1}', '{U}'];
const RIDDLER: LegalAction = {
  actionType: LegalActionType.CAST_SPELL,
  objectId: 7,
  manaCost: ['{3}', '{U}', '{U}'],
  alternativeCosts: [{ castWay: CastWay.WARP, manaCost: WARP_COST }],
};
const PASS: LegalAction = { actionType: LegalActionType.PASS_PRIORITY };
const TWO_MANA_ONLY = (cost: readonly string[]) => cost.length <= WARP_COST.length;

describe('canOnlyPass with an alternative cost', () => {
  it('does not pass while the warp cost is affordable', () => {
    expect(canOnlyPass([PASS, RIDDLER], TWO_MANA_ONLY)).toBe(false);
  });

  it('passes when neither the mana cost nor the warp cost is affordable', () => {
    expect(canOnlyPass([PASS, RIDDLER], () => false)).toBe(true);
  });
});
