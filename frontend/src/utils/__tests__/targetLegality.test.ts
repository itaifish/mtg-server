import { describe, expect, it } from 'vitest';
import { objectTarget, playerTarget } from '@/types/actions';
import { TargetKind } from '@/types/enums';
import { canChooseTarget, isSameTarget, legalPrefix, legalTargetLists } from '../targetLegality';

const MY_CREATURE = 11;
const THEIR_CREATURE = 21;
const HEXPROOF_CREATURE = 22;
const OPPONENT = 'p2';

const mine = objectTarget(MY_CREATURE);
const theirs = objectTarget(THEIR_CREATURE);
const hexproof = objectTarget(HEXPROOF_CREATURE);
const opponent = playerTarget(OPPONENT);

/** "Target creature you control fights target creature you don't control." */
const FIGHT = [[mine], [theirs]];

describe('isSameTarget', () => {
  it('matches players by id and objects by id', () => {
    expect(isSameTarget(opponent, playerTarget(OPPONENT))).toBe(true);
    expect(isSameTarget(mine, objectTarget(MY_CREATURE))).toBe(true);
    expect(isSameTarget(mine, theirs)).toBe(false);
  });

  it('never matches a player with an object', () => {
    expect(isSameTarget(opponent, mine)).toBe(false);
  });
});

describe('legalTargetLists', () => {
  it('gives one list for each requirement, in order', () => {
    const requirements = [
      { validKinds: [TargetKind.CREATURE], legalTargets: [mine] },
      { validKinds: [TargetKind.CREATURE], legalTargets: [theirs] },
    ];

    expect(legalTargetLists(requirements)).toEqual(FIGHT);
  });

  it('keeps an empty list, which says that nothing is legal', () => {
    expect(legalTargetLists([{ validKinds: [TargetKind.CREATURE], legalTargets: [] }])).toEqual([[]]);
  });

  it('gives nothing when an older server sent a requirement without a list', () => {
    const requirements = [
      { validKinds: [TargetKind.CREATURE], legalTargets: [mine] },
      { validKinds: [TargetKind.CREATURE] },
    ];

    expect(legalTargetLists(requirements)).toBeUndefined();
  });

  it('gives no lists for an action without targets', () => {
    expect(legalTargetLists([])).toEqual([]);
  });
});

describe('canChooseTarget', () => {
  it('takes only a target the server lists for the next place', () => {
    const first = { requiredTargets: 2, selectedTargets: [], legalTargets: FIGHT };

    expect(canChooseTarget(first, mine)).toBe(true);
    expect(canChooseTarget(first, theirs)).toBe(false);
    expect(canChooseTarget(first, hexproof)).toBe(false);
    expect(canChooseTarget(first, opponent)).toBe(false);
  });

  it('reads the list of the second target once the first is chosen', () => {
    const second = { requiredTargets: 2, selectedTargets: [mine], legalTargets: FIGHT };

    expect(canChooseTarget(second, theirs)).toBe(true);
    expect(canChooseTarget(second, mine)).toBe(false);
  });

  it('takes no target after the last one', () => {
    const full = { requiredTargets: 2, selectedTargets: [mine, theirs], legalTargets: FIGHT };

    expect(canChooseTarget(full, theirs)).toBe(false);
  });

  it('takes every target when the server sent no lists', () => {
    const unknown = { requiredTargets: 1, selectedTargets: [] };

    expect(canChooseTarget(unknown, hexproof)).toBe(true);
    expect(canChooseTarget(unknown, opponent)).toBe(true);
  });
});

describe('legalPrefix', () => {
  it('keeps targets that are each legal in their place', () => {
    expect(legalPrefix([mine, theirs], FIGHT)).toEqual([mine, theirs]);
  });

  it('drops a target that moved up into a place it is not legal for, and the ones after it', () => {
    expect(legalPrefix([theirs], FIGHT)).toEqual([]);
    expect(legalPrefix([mine, hexproof, theirs], [[mine], [theirs], [theirs]])).toEqual([mine]);
  });

  it('keeps every target when the server sent no lists', () => {
    expect(legalPrefix([hexproof, opponent], undefined)).toEqual([hexproof, opponent]);
  });
});
