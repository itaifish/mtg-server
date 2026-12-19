import { describe, expect, it } from 'vitest';
import { AutoPassMode } from '@/types/enums';
import { PASS_UNTIL_MODES, isPassUntilMode } from '../passUntil';

describe('passUntil', () => {
  it('lists the three stops in the order the menu shows them', () => {
    expect(PASS_UNTIL_MODES).toEqual([
      AutoPassMode.UNTIL_STACK_EMPTY,
      AutoPassMode.UNTIL_END_OF_TURN,
      AutoPassMode.UNTIL_MY_NEXT_TURN,
    ]);
  });

  it('tells the pass until modes from the other auto-pass modes', () => {
    expect(isPassUntilMode(AutoPassMode.UNTIL_STACK_EMPTY)).toBe(true);
    expect(isPassUntilMode(AutoPassMode.UNTIL_STACK_OR_TURN)).toBe(false);
    expect(isPassUntilMode(AutoPassMode.NONE)).toBe(false);
    expect(isPassUntilMode(undefined)).toBe(false);
  });
});
