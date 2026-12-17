import { describe, expect, it } from 'vitest';
import { canBlockDespiteEvasion } from '../blockEvasion';

const GROUND = { keywords: [] };
const FLIER = { keywords: ['Flying', 'Lifelink'] };
const REACH = { keywords: ['Reach'] };

describe('canBlockDespiteEvasion', () => {
  it('lets any creature block a creature without flying', () => {
    expect(canBlockDespiteEvasion(GROUND, GROUND)).toBe(true);
    expect(canBlockDespiteEvasion(FLIER, GROUND)).toBe(true);
  });

  it('lets only flying or reach block a flier', () => {
    expect(canBlockDespiteEvasion(GROUND, FLIER)).toBe(false);
    expect(canBlockDespiteEvasion(FLIER, FLIER)).toBe(true);
    expect(canBlockDespiteEvasion(REACH, FLIER)).toBe(true);
  });

  it('treats missing keywords as none', () => {
    expect(canBlockDespiteEvasion({}, FLIER)).toBe(false);
    expect(canBlockDespiteEvasion({}, {})).toBe(true);
  });
});
