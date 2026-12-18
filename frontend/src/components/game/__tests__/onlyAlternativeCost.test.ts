import { describe, expect, it } from 'vitest';
import { CastWay } from '@/types/enums';
import type { AlternativeCost } from '@/types/models';
import { onlyAlternativeCost } from '../alternativeCost';

const FLASHBACK: AlternativeCost = { castWay: CastWay.FLASHBACK, manaCost: ['{2}', '{R}'] };
const SPECTACLE: AlternativeCost = { castWay: CastWay.SPECTACLE, manaCost: ['{R}'] };
const EVOKE: AlternativeCost = { castWay: CastWay.EVOKE, manaCost: [] };

describe('onlyAlternativeCost', () => {
  it('is the flashback cost when the cast lists the same cost', () => {
    expect(onlyAlternativeCost([FLASHBACK], ['{2}', '{R}'])).toBe(FLASHBACK);
  });

  it('is null when the listed cost is another cost, as for spectacle on a card with a mana cost', () => {
    expect(onlyAlternativeCost([SPECTACLE], ['{2}', '{R}'])).toBeNull();
  });

  it('is null when the card has two alternative costs', () => {
    expect(onlyAlternativeCost([FLASHBACK, EVOKE], ['{2}', '{R}'])).toBeNull();
  });

  it('is null when the card has no alternative cost', () => {
    expect(onlyAlternativeCost([], ['{R}'])).toBeNull();
  });
});
