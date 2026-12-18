import { beforeEach, describe, expect, it } from 'vitest';
import { objectTarget, playerTarget } from '@/types/actions';
import { LegalActionType } from '@/types/enums';
import type { TargetRelation } from '@/types/models';
import { useUiStore } from '../uiStore';

const bob = playerTarget('p2');
const carol = playerTarget('p3');
const bobCreature = objectTarget(21);
const carolCreature = objectTarget(31);

/** CR 115.1: "target creature that player controls". */
const RELATION: TargetRelation = {
  ofTarget: 0,
  choices: [
    { earlierTarget: bob, legalTargets: [bobCreature] },
    { earlierTarget: carol, legalTargets: [carolCreature] },
  ],
};

const LISTS = [[bob, carol], [bobCreature, carolCreature]];

const selected = () => useUiStore.getState().targetingMode?.selectedTargets;

describe('uiStore targeting with a target that depends on an earlier one', () => {
  beforeEach(() => {
    useUiStore.getState().reset();
    useUiStore.getState().enterTargetingMode({
      actionType: LegalActionType.CAST_SPELL,
      requiredTargets: LISTS.length,
      legalTargets: LISTS,
      relations: [undefined, RELATION],
    });
  });

  it('adds the creature of the chosen player', () => {
    useUiStore.getState().addTarget(carol);
    useUiStore.getState().addTarget(carolCreature);

    expect(selected()).toEqual([carol, carolCreature]);
  });

  it('does not add the creature of another player', () => {
    useUiStore.getState().addTarget(carol);
    useUiStore.getState().addTarget(bobCreature);

    expect(selected()).toEqual([carol]);
  });

  it('removes the creature with the player it depends on', () => {
    useUiStore.getState().addTarget(carol);
    useUiStore.getState().addTarget(carolCreature);

    useUiStore.getState().removeTarget(carol);

    expect(selected()).toEqual([]);
  });
});
