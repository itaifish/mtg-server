import { describe, expect, it } from 'vitest';
import { objectTarget, playerTarget } from '@/types/actions';
import { TargetKind } from '@/types/enums';
import type { TargetRelation } from '@/types/models';
import {
  canChooseTarget,
  legalPrefix,
  relatedTargets,
  targetRelations,
  withRelatedOnly,
} from '../targetLegality';

const bob = playerTarget('p2');
const carol = playerTarget('p3');
const dave = playerTarget('p4');
const bobCreature = objectTarget(21);
const carolCreature = objectTarget(31);
const carolWalker = objectTarget(32);

/** CR 115.1: "target creature that player controls", where the first target is a player or a planeswalker. */
const RELATION: TargetRelation = {
  ofTarget: 0,
  choices: [
    { earlierTarget: bob, legalTargets: [bobCreature] },
    { earlierTarget: carol, legalTargets: [carolCreature] },
    { earlierTarget: carolWalker, legalTargets: [carolCreature] },
  ],
};
const LISTS = [[bob, carol, carolWalker], [bobCreature, carolCreature]];
const RELATIONS = [undefined, RELATION];

function choice(selectedTargets: ReturnType<typeof playerTarget>[]) {
  return { requiredTargets: LISTS.length, selectedTargets, legalTargets: LISTS, relations: RELATIONS };
}

describe('relatedTargets', () => {
  it('gives the targets that go with the chosen player', () => {
    expect(relatedTargets(RELATION, [carol])).toEqual([carolCreature]);
  });

  it('gives the targets that go with the chosen planeswalker', () => {
    expect(relatedTargets(RELATION, [carolWalker])).toEqual([carolCreature]);
  });

  it('gives no target for an earlier target the relation does not list', () => {
    expect(relatedTargets(RELATION, [dave])).toEqual([]);
  });

  it('is undefined while the earlier target is not chosen, and without a relation', () => {
    expect(relatedTargets(RELATION, [])).toBeUndefined();
    expect(relatedTargets(undefined, [bob])).toBeUndefined();
  });
});

describe('withRelatedOnly', () => {
  it('keeps the order of the list and drops the targets of other players', () => {
    expect(withRelatedOnly(LISTS[1], RELATION, [bob])).toEqual([bobCreature]);
  });

  it('keeps every target while the earlier target is not chosen', () => {
    expect(withRelatedOnly(LISTS[1], RELATION, [])).toEqual(LISTS[1]);
  });

  it('never adds a related target that the list does not have', () => {
    expect(withRelatedOnly([bobCreature], RELATION, [carol])).toEqual([]);
  });
});

describe('targetRelations', () => {
  it('gives one entry for each requirement, in order', () => {
    const requirements = [
      { validKinds: [TargetKind.PLAYER], legalTargets: LISTS[0] },
      { validKinds: [TargetKind.CREATURE], legalTargets: LISTS[1], relation: RELATION },
    ];

    expect(targetRelations(requirements)).toEqual(RELATIONS);
  });

  it('is undefined when no target depends on an earlier one', () => {
    expect(targetRelations([{ validKinds: [TargetKind.CREATURE], legalTargets: LISTS[1] }])).toBeUndefined();
  });
});

describe('canChooseTarget with a relation', () => {
  it('takes the creature of the chosen player', () => {
    expect(canChooseTarget(choice([bob]), bobCreature)).toBe(true);
  });

  it('refuses the creature of another player', () => {
    expect(canChooseTarget(choice([bob]), carolCreature)).toBe(false);
  });

  it('takes the creature of the controller of the chosen planeswalker', () => {
    expect(canChooseTarget(choice([carolWalker]), carolCreature)).toBe(true);
    expect(canChooseTarget(choice([carolWalker]), bobCreature)).toBe(false);
  });
});

describe('legalPrefix with a relation', () => {
  it('keeps a related pair', () => {
    expect(legalPrefix([carol, carolCreature], LISTS, RELATIONS)).toEqual([carol, carolCreature]);
  });

  it('drops the later target of a pair that is not related', () => {
    expect(legalPrefix([carol, bobCreature], LISTS, RELATIONS)).toEqual([carol]);
  });
});
