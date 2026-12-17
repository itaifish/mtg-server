import { describe, expect, it } from 'vitest';
import { counterLabel } from '../counterLabel';

describe('counterLabel', () => {
  it('adds up +1/+1 and -1/-1 counters with their signs', () => {
    expect(counterLabel('PowerToughness(PtModifier { power: 1, toughness: 1 })', 2)).toBe('+2/+2');
    expect(counterLabel('PowerToughness(PtModifier { power: -1, toughness: -1 })', 3)).toBe('-3/-3');
    expect(counterLabel('PowerToughness', 1)).toBe('+1/+1');
  });

  it('names the color or card name chosen for the permanent', () => {
    expect(counterLabel('Named("color:Red")', 1)).toBe('Chosen color: Red');
    expect(counterLabel('Named("card-name:Lightning Bolt")', 1)).toBe('Chosen name: Lightning Bolt');
  });

  it('shows other named counters by name and count', () => {
    expect(counterLabel('Named("luck")', 1)).toBe('luck x1');
    expect(counterLabel('Named("oil")', 4)).toBe('oil x4');
  });

  it('hides the counters that only link a permanent to the card it exiled', () => {
    expect(counterLabel('Named("Imprint:42")', 1)).toBeUndefined();
    expect(counterLabel('Named("ExiledWith:42")', 1)).toBeUndefined();
  });

  it('spells out the other counter kinds in words', () => {
    expect(counterLabel('Loyalty', 3)).toBe('loyalty x3');
    expect(counterLabel('FirstStrike', 1)).toBe('first strike x1');
  });
});
