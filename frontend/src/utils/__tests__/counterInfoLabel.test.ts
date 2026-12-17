import { describe, expect, it } from 'vitest';
import { counterInfoLabel, isPowerToughnessCounter } from '../counterLabel';
import type { CounterInfo } from '@/types/api';

const MINUS_ONE = 'PowerToughness(PtModifier { power: -1, toughness: -1 })';

describe('counterInfoLabel with the kind and label the server sends', () => {
  it('multiplies the power and toughness deltas by the count', () => {
    const counter: CounterInfo = { counterType: MINUS_ONE, count: 3, kind: 'POWER_TOUGHNESS', label: '-1/-1', powerDelta: -1, toughnessDelta: -1 };
    expect(counterInfoLabel(counter)).toBe('-3/-3');
  });

  it('reads the label and not the internal form', () => {
    const counter: CounterInfo = { counterType: 'SomethingNew', count: 2, kind: 'NAMED', label: 'oil' };
    expect(counterInfoLabel(counter)).toBe('oil x2');
  });

  it('shows keyword, stun and shield counters by label and count', () => {
    expect(counterInfoLabel({ counterType: 'Flying', count: 1, kind: 'KEYWORD', label: 'flying' })).toBe('flying x1');
    expect(counterInfoLabel({ counterType: 'Stun', count: 2, kind: 'STUN', label: 'stun' })).toBe('stun x2');
  });

  it('introduces a recorded choice by its kind', () => {
    expect(counterInfoLabel({ counterType: 'Named("color:Red")', count: 1, kind: 'CHOSEN_COLOR', label: 'Red', chosenColor: 'RED' })).toBe('Chosen color: Red');
    expect(counterInfoLabel({ counterType: 'Named("card-name:Bolt")', count: 1, kind: 'CHOSEN_NAME', label: 'Lightning Bolt' })).toBe('Chosen name: Lightning Bolt');
    expect(counterInfoLabel({ counterType: 'Named("number:3")', count: 1, kind: 'CHOSEN_NUMBER', label: '3' })).toBe('Chosen number: 3');
  });

  it('hides a counter that links the permanent to a card it exiled', () => {
    expect(counterInfoLabel({ counterType: 'Named("Imprint:42")', count: 1, kind: 'LINKED_CARD', label: 'exiled card' })).toBeUndefined();
  });
});

describe('counterInfoLabel from a server older than the kind field', () => {
  it('parses the internal form', () => {
    expect(counterInfoLabel({ counterType: MINUS_ONE, count: 2 })).toBe('-2/-2');
    expect(counterInfoLabel({ counterType: 'Named("color:Red")', count: 1 })).toBe('Chosen color: Red');
    expect(counterInfoLabel({ counterType: 'Named("Imprint:42")', count: 1 })).toBeUndefined();
  });
});

describe('isPowerToughnessCounter', () => {
  it('reads the kind when the server sends it', () => {
    expect(isPowerToughnessCounter({ counterType: 'Anything', count: 1, kind: 'POWER_TOUGHNESS', label: '+1/+1' })).toBe(true);
    expect(isPowerToughnessCounter({ counterType: 'PowerToughness', count: 1, kind: 'NAMED', label: 'x' })).toBe(false);
  });

  it('reads the internal form without the kind', () => {
    expect(isPowerToughnessCounter({ counterType: MINUS_ONE, count: 1 })).toBe(true);
    expect(isPowerToughnessCounter({ counterType: 'Loyalty', count: 1 })).toBe(false);
  });
});
