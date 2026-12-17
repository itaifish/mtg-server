import { describe, expect, it } from 'vitest';
import { assignSacrifices, NO_SACRIFICE, sacrificeKey } from '../sacrificeAssignment';

const FOOD_A = 30;
const FOOD_B = 31;
const FOOD_C = 32;

describe('assignSacrifices', () => {
  it('gives one permanent to one need only', () => {
    const one = { candidates: [FOOD_A], count: 1 };

    expect(assignSacrifices([one])).toEqual([[FOOD_A]]);
    expect(assignSacrifices([one, one])).toBeUndefined();
  });

  it('gives the first need its first candidate when the others have another', () => {
    const either = { candidates: [FOOD_A, FOOD_B], count: 1 };

    expect(assignSacrifices([either, either])).toEqual([[FOOD_A], [FOOD_B]]);
  });

  it('moves the first need off a permanent that only another need can take', () => {
    const either = { candidates: [FOOD_A, FOOD_B], count: 1 };
    const onlyA = { candidates: [FOOD_A], count: 1 };

    expect(assignSacrifices([either, onlyA])).toEqual([[FOOD_B], [FOOD_A]]);
  });

  it('gives a need as many different permanents as it sacrifices', () => {
    const two = { candidates: [FOOD_A, FOOD_B, FOOD_C], count: 2 };
    const assigned = assignSacrifices([two, { candidates: [FOOD_A], count: 1 }]);

    expect(assigned?.[0].sort()).toEqual([FOOD_B, FOOD_C]);
    expect(assigned?.[1]).toEqual([FOOD_A]);
    expect(assignSacrifices([two, two])).toBeUndefined();
  });

  it('asks nothing for an ability that sacrifices nothing', () => {
    expect(assignSacrifices([NO_SACRIFICE, { candidates: [FOOD_A], count: 1 }])).toEqual([[], [FOOD_A]]);
    expect(assignSacrifices([])).toEqual([]);
  });
});

describe('sacrificeKey', () => {
  it('is the same for the same permanents in any order', () => {
    expect(sacrificeKey({ candidates: [FOOD_B, FOOD_A], count: 1 }))
      .toBe(sacrificeKey({ candidates: [FOOD_A, FOOD_B], count: 1 }));
    expect(sacrificeKey({ candidates: [FOOD_A], count: 1 }))
      .not.toBe(sacrificeKey({ candidates: [FOOD_A, FOOD_B], count: 1 }));
    expect(sacrificeKey(undefined)).toBe('');
  });
});
