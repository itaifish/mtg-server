import { describe, expect, it } from 'vitest';
import { numberRange, tidyPrompt } from './promptText';

describe('tidyPrompt energy', () => {
  it('spells out the energy symbol', () => {
    expect(tidyPrompt('Choose how much {E} to pay')).toBe('Choose how much energy to pay');
  });
});

describe('numberRange', () => {
  it('says the lowest and highest choice', () => {
    expect(numberRange({ min: 0, max: 2 })).toBe('Choose from 0 to 2.');
  });

  it('says when there is only one choice', () => {
    expect(numberRange({ min: 3, max: 3 })).toBe('The only choice is 3.');
  });
});
