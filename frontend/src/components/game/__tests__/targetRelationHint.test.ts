import { describe, expect, it } from 'vitest';
import { objectTarget, playerTarget } from '@/types/actions';
import type { TargetRelation } from '@/types/models';
import { targetRelationHint } from '../targetRelationHint';
import { OPPONENT } from './gameA11yFixtures';
import {
  BLAZE_RELATION,
  BOB_GOBLIN,
  CAROL_CHANDRA,
  CHANDRA_NAME,
  MY_BEARS,
  THIRD_PLAYER,
  THIRD_PLAYER_NAME,
  THREE_PLAYER_GAME,
} from './targetRelationFixtures';

const SECOND_SLOT = 1;

describe('targetRelationHint', () => {
  it('names the chosen player as the controller the next target needs', () => {
    expect(targetRelationHint(BLAZE_RELATION, [playerTarget(THIRD_PLAYER)], SECOND_SLOT, THREE_PLAYER_GAME))
      .toBe(`Target 2 must be controlled by ${THIRD_PLAYER_NAME}, the player you chose for target 1.`);
  });

  it('names the controller of the chosen planeswalker', () => {
    expect(targetRelationHint(BLAZE_RELATION, [objectTarget(CAROL_CHANDRA)], SECOND_SLOT, THREE_PLAYER_GAME))
      .toBe(`Target 2 must be controlled by ${THIRD_PLAYER_NAME}, who controls ${CHANDRA_NAME}, your target 1.`);
  });

  it('says so when the chosen player controls nothing that fits', () => {
    const relation: TargetRelation = { ofTarget: 0, choices: [{ earlierTarget: playerTarget(OPPONENT), legalTargets: [] }] };

    expect(targetRelationHint(relation, [playerTarget(OPPONENT)], SECOND_SLOT, THREE_PLAYER_GAME))
      .toBe('Target 2 must be controlled by Bob, the player you chose for target 1. There is no such target now.');
  });

  it('does not claim a controller when the related targets belong to several players', () => {
    const relation: TargetRelation = {
      ofTarget: 0,
      choices: [{ earlierTarget: playerTarget(OPPONENT), legalTargets: [objectTarget(MY_BEARS), objectTarget(BOB_GOBLIN)] }],
    };

    expect(targetRelationHint(relation, [playerTarget(OPPONENT)], SECOND_SLOT, THREE_PLAYER_GAME))
      .toBe('Target 2 depends on target 1. Only the targets that go with Bob are listed.');
  });

  it('says nothing before the earlier target is chosen, and for a target with no relation', () => {
    expect(targetRelationHint(BLAZE_RELATION, [], SECOND_SLOT, THREE_PLAYER_GAME)).toBeUndefined();
    expect(targetRelationHint(undefined, [playerTarget(OPPONENT)], SECOND_SLOT, THREE_PLAYER_GAME)).toBeUndefined();
  });
});
