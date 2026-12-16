import { describe, expect, it } from 'vitest';
import { bestowCostOf } from '../bestowCost';

const PHOENIX_TEXT = 'Bestow\u2014{R}, Collect evidence 6. (To pay this bestow cost, pay {R} and exile cards with total mana value 6 or greater from your graveyard.)\nFlying, haste';
const NIMBUS_TEXT = 'Flying\nBestow {4}{W} (If you cast this card for its bestow cost, it is an Aura spell with enchant creature.)';

describe('bestowCostOf', () => {
  it('reads the mana of a bestow cost that has another cost after it', () => {
    expect(bestowCostOf(PHOENIX_TEXT)).toEqual(['{R}']);
  });

  it('reads a bestow cost on a later line', () => {
    expect(bestowCostOf(NIMBUS_TEXT)).toEqual(['{4}', '{W}']);
  });

  it('finds nothing in text without bestow', () => {
    expect(bestowCostOf('Lightning Bolt deals 3 damage to any target.')).toBeUndefined();
  });

  it('ignores the word bestow inside a line', () => {
    expect(bestowCostOf('You may cast this card from your graveyard using its bestow ability.')).toBeUndefined();
  });
});
