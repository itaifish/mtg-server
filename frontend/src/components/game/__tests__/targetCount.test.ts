import { describe, expect, it } from 'vitest';
import { fewestTargetsFor, targetCountHint } from '../targetCount';

const TWO_SLOTS = 2;

describe('fewestTargetsFor', () => {
  it('requires every slot when the server sends no fewest count', () => {
    expect(fewestTargetsFor(TWO_SLOTS, undefined)).toBe(TWO_SLOTS);
  });

  it('uses the server count, kept between none and every slot', () => {
    expect(fewestTargetsFor(TWO_SLOTS, 1)).toBe(1);
    expect(fewestTargetsFor(TWO_SLOTS, 0)).toBe(0);
    expect(fewestTargetsFor(TWO_SLOTS, 5)).toBe(TWO_SLOTS);
    expect(fewestTargetsFor(TWO_SLOTS, -1)).toBe(0);
  });
});

describe('targetCountHint', () => {
  it('reads as before when every target is required', () => {
    expect(targetCountHint(0, 1, 1)).toBe('Pick a target below or click it on the table (0/1).');
  });

  it('says how many targets are needed when some are optional', () => {
    expect(targetCountHint(1, 1, TWO_SLOTS))
      .toBe('Pick up to 2 targets below or click them on the table (1/2). Choose at least 1.');
    expect(targetCountHint(0, 0, TWO_SLOTS))
      .toBe('Pick up to 2 targets below or click them on the table (0/2). You can also choose none.');
  });
});
