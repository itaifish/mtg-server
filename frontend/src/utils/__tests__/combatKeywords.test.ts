import { describe, expect, it } from 'vitest';
import { combatKeywordWords } from '../combatKeywords';

describe('combatKeywordWords', () => {
  it('spells out the keywords that matter in a block and drops the rest', () => {
    expect(combatKeywordWords(['Ascend', 'FirstStrike', 'Lifelink'])).toEqual(['first strike', 'lifelink']);
  });

  it('is empty for a creature with no keywords', () => {
    expect(combatKeywordWords(undefined)).toEqual([]);
    expect(combatKeywordWords(['Mobilize'])).toEqual([]);
  });
});
