import { describe, expect, it } from 'vitest';
import { playerTarget } from '@/types/actions';
import { targetRelationHint } from '../targetRelationHint';
import { ME, OPPONENT } from './gameA11yFixtures';
import { BLAZE_RELATION, THREE_PLAYER_GAME } from './targetRelationFixtures';

const SECOND_SLOT = 1;

describe('targetRelationHint for the player who reads it', () => {
  it('says "you" when the player chose themselves for the first target', () => {
    expect(targetRelationHint(BLAZE_RELATION, [playerTarget(ME)], SECOND_SLOT, THREE_PLAYER_GAME, ME))
      .toBe('Target 2 must be controlled by you, because you chose yourself for target 1.');
  });

  it('keeps the name of another player', () => {
    expect(targetRelationHint(BLAZE_RELATION, [playerTarget(OPPONENT)], SECOND_SLOT, THREE_PLAYER_GAME, ME))
      .toBe('Target 2 must be controlled by Bob, the player you chose for target 1.');
  });
});
