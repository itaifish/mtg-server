import { describe, expect, it } from 'vitest';
import type { DecisionModeOption } from '@/types/api';
import { labelParts, optionRows } from './modeOptions';

const options = (...labels: string[]): DecisionModeOption[] => labels.map((label) => ({ label }));

describe('optionRows', () => {
  it('shares one row for the same card name when one option is picked', () => {
    expect(optionRows(options('Plains', 'Sacred Foundry', 'Plains', 'Mountain', 'Plains'), 1)).toEqual([
      { label: 'Plains', indices: [0, 2, 4] },
      { label: 'Sacred Foundry', indices: [1] },
      { label: 'Mountain', indices: [3] },
    ]);
  });

  it('keeps every option when two are picked, so the same card can be chosen twice', () => {
    expect(optionRows(options('Plains', 'Plains'), 2)).toEqual([
      { label: 'Plains', indices: [0] },
      { label: 'Plains', indices: [1] },
    ]);
  });
});

describe('labelParts', () => {
  it('reads mana symbols out of a label', () => {
    expect(labelParts('Dash {1}{R}')).toEqual([
      { text: 'Dash ' },
      { symbols: ['{1}', '{R}'] },
    ]);
  });

  it('keeps a label without mana as one text part', () => {
    expect(labelParts('Find nothing')).toEqual([{ text: 'Find nothing' }]);
  });

  it('keeps the words between two separate symbol groups', () => {
    expect(labelParts('Surge {U} or {2}{U}')).toEqual([
      { text: 'Surge ' },
      { symbols: ['{U}'] },
      { text: ' or ' },
      { symbols: ['{2}', '{U}'] },
    ]);
  });
});
