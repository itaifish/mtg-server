import { describe, expect, it } from 'vitest';
import { CONFIRM_NEXT_STEP, payHint, TARGETS_NEXT_STEP } from '../CastingOverlay';

const NO_BESTOW = false;
const NO_CONVOKE = false;
const POOL_PAYS = true;
const POOL_SHORT = false;

describe('payHint with the next step', () => {
  it('sends a free ability with targets to the targets', () => {
    expect(payHint(NO_BESTOW, [], NO_CONVOKE, POOL_PAYS, TARGETS_NEXT_STEP))
      .toBe('No mana is needed. Choose targets to go ahead.');
  });

  it('says the pool pays when it holds the cost already', () => {
    expect(payHint(NO_BESTOW, ['{2}', '{R}'], NO_CONVOKE, POOL_PAYS, CONFIRM_NEXT_STEP))
      .toBe('Your mana pool pays this cost. Confirm to go ahead.');
    expect(payHint(NO_BESTOW, ['{R}'], NO_CONVOKE, POOL_PAYS, TARGETS_NEXT_STEP))
      .toBe('Your mana pool pays this cost. Choose targets to go ahead.');
  });

  it('asks for lands while the pool is short', () => {
    expect(payHint(NO_BESTOW, ['{2}', '{R}'], NO_CONVOKE, POOL_SHORT, TARGETS_NEXT_STEP))
      .toBe('Tap lands to add mana, then confirm.');
  });
});
