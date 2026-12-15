import { describe, expect, it } from 'vitest';
import { abilityLabel } from '../abilityLabel';

describe('abilityLabel', () => {
  it('turns an effect identifier into words', () => {
    expect(abilityLabel('{T}, Pay 1 life, Sacrifice this: SearchLibrary')).toBe('{T}, Pay 1 life, Sacrifice this: Search library');
  });

  it('keeps only the costs when the effect name says nothing', () => {
    expect(abilityLabel('-2: Sequence')).toBe('-2');
  });

  it('leaves text that is already a sentence alone', () => {
    expect(abilityLabel('{T}: Return the exiled card to its owner\'s hand.')).toBe('{T}: Return the exiled card to its owner\'s hand.');
  });
});
