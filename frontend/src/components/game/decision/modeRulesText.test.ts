import { describe, expect, it } from 'vitest';
import { modeRulesText } from './modeRulesText';

const TEST_OF_COURAGE = 'Choose one —\n• Alter the Past — Exile target card from a graveyard. You gain 2 life.\n'
  + '• Obliterate the Transwarp Network — Destroy target artifact or enchantment with mana value 3 or less.';

describe('modeRulesText', () => {
  it('finds the text of a named mode', () => {
    expect(modeRulesText(TEST_OF_COURAGE, 'Alter the Past')).toBe('Exile target card from a graveyard. You gain 2 life.');
  });

  it('finds nothing for a label no line names', () => {
    expect(modeRulesText(TEST_OF_COURAGE, 'Alter')).toBeUndefined();
    expect(modeRulesText(undefined, 'Alter the Past')).toBeUndefined();
  });
});
