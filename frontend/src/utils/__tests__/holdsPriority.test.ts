import { describe, expect, it } from 'vitest';
import { holdsPriority } from '../idleAutoPass';

const ME = 'alice';
const OPPONENT = 'bob';

describe('holdsPriority', () => {
  it('holds while the top of the stack is the player\'s', () => {
    expect(holdsPriority(true, [{ controller: OPPONENT }, { controller: ME }], ME)).toBe(true);
  });

  it('does not hold when the top of the stack is the opponent\'s', () => {
    expect(holdsPriority(true, [{ controller: ME }, { controller: OPPONENT }], ME)).toBe(false);
  });

  it('does not hold with an empty stack or with the setting off', () => {
    expect(holdsPriority(true, [], ME)).toBe(false);
    expect(holdsPriority(false, [{ controller: ME }], ME)).toBe(false);
  });
});
