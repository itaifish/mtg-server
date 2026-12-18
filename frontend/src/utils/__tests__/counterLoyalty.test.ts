import { describe, expect, it } from 'vitest';
import { countersBesidesLoyalty, countersWithLoyalty } from '../counterLabel';
import type { CounterInfo } from '@/types/api';

const loyalty: CounterInfo = { counterType: 'Loyalty', count: 4, kind: 'LOYALTY', label: 'loyalty' };
const stun: CounterInfo = { counterType: 'Stun', count: 1, kind: 'STUN', label: 'stun' };

describe('countersWithLoyalty', () => {
  it('replaces the loyalty counter entry with the loyalty the server prints', () => {
    expect(countersWithLoyalty([loyalty], 4)).toEqual([loyalty]);
  });

  it('drops the old loyalty counter when the loyalty dropped', () => {
    expect(countersWithLoyalty([loyalty], 1)).toEqual([{ ...loyalty, count: 1 }]);
  });

  it('keeps other counters beside the loyalty', () => {
    expect(countersWithLoyalty([stun, loyalty], 3)).toEqual([stun, { ...loyalty, count: 3 }]);
  });

  it('lists counters without a loyalty field as they are', () => {
    expect(countersWithLoyalty([stun], undefined)).toEqual([stun]);
  });
});

describe('countersBesidesLoyalty', () => {
  it('leaves the loyalty out of a view that prints the loyalty by itself', () => {
    expect(countersBesidesLoyalty([stun, loyalty])).toEqual([stun]);
  });

  it('reads the internal counter type from a server without the kind field', () => {
    expect(countersBesidesLoyalty([{ counterType: 'Loyalty', count: 2 }, stun])).toEqual([stun]);
  });
});
