import { describe, expect, it } from 'vitest';
import { displayCost } from '../displayCost';

describe('displayCost for a reduced cost', () => {
  it('reads {0}{R} as {R}', () => {
    expect(displayCost(['{0}', '{R}'])).toEqual(['{R}']);
  });

  it('reads {0} with a hybrid symbol as the hybrid symbol', () => {
    expect(displayCost(['{0}', '{R/G}'])).toEqual(['{R/G}']);
  });

  it('keeps {0} when it is the whole cost', () => {
    expect(displayCost(['{0}'])).toEqual(['{0}']);
  });

  it('keeps generic mana that is left after a reduction', () => {
    expect(displayCost(['{1}', '{U}'])).toEqual(['{1}', '{U}']);
  });

  it('keeps X beside a {0}', () => {
    expect(displayCost(['{X}', '{0}', '{W}'])).toEqual(['{X}', '{W}']);
  });
});
