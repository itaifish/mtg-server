import { describe, expect, it } from 'vitest';
import { sourceCostRank } from '../manaSearch';
import type { AbilityCostInfo } from '@/types/models';

function cost(kind: AbilityCostInfo['kind']): AbilityCostInfo {
  return { kind, description: kind };
}

const TAP = cost('TAP');

describe('sourceCostRank', () => {
  it('treats a missing cost as tap only', () => {
    expect(sourceCostRank(undefined)).toBe(sourceCostRank([TAP]));
  });

  it('ranks another cost above a tap', () => {
    expect(sourceCostRank([TAP, cost('PAY_LIFE')])).toBeGreaterThan(sourceCostRank([TAP]));
    expect(sourceCostRank([TAP, cost('PAY_LIFE')])).toBeLessThan(sourceCostRank([cost('SACRIFICE')]));
  });

  it('ranks losing a permanent above another cost', () => {
    for (const kind of ['SACRIFICE', 'SACRIFICE_SELF', 'EXILE_SELF'] as const) {
      expect(sourceCostRank([TAP, cost(kind)])).toBeGreaterThan(sourceCostRank([cost('PAY_LIFE')]));
    }
  });
});
