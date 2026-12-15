import { describe, expect, it } from 'vitest';
import { showsSummoningSickness } from '../summoningSickness';

describe('showsSummoningSickness', () => {
  it('shows for a creature that entered this turn', () => {
    expect(showsSummoningSickness({ summoningSick: true, cardTypes: ['Artifact', 'Creature'] })).toBe(true);
  });

  it('does not show for a land that entered this turn', () => {
    expect(showsSummoningSickness({ summoningSick: true, cardTypes: ['Land'] })).toBe(false);
  });

  it('does not show for a creature that has been there since the turn began', () => {
    expect(showsSummoningSickness({ summoningSick: false, cardTypes: ['Creature'] })).toBe(false);
  });
});
