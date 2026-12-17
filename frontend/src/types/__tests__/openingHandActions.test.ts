import { describe, expect, it } from 'vitest';
import { createRevealOpeningHand } from '../actions';

describe('opening hand actions', () => {
  it('sends the object id of the card to reveal or begin the game with', () => {
    expect(createRevealOpeningHand(42)).toEqual({ revealOpeningHand: { objectId: 42 } });
  });
});
