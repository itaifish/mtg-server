import { beforeEach, describe, expect, it } from 'vitest';
import { objectTarget, playerTarget } from '@/types/actions';
import { LegalActionType } from '@/types/enums';
import { useUiStore } from '../uiStore';

const MY_CREATURE = 11;
const THEIR_CREATURE = 21;
const HEXPROOF_CREATURE = 22;

const mine = objectTarget(MY_CREATURE);
const theirs = objectTarget(THEIR_CREATURE);
const hexproof = objectTarget(HEXPROOF_CREATURE);
const opponent = playerTarget('p2');

const selected = () => useUiStore.getState().targetingMode?.selectedTargets;

function target(legalTargets?: ReturnType<typeof objectTarget>[][]) {
  useUiStore.getState().enterTargetingMode({
    actionType: LegalActionType.CAST_SPELL,
    requiredTargets: legalTargets?.length ?? 1,
    legalTargets,
  });
}

describe('uiStore targeting with the server\'s legal targets', () => {
  beforeEach(() => {
    useUiStore.getState().reset();
  });

  it('adds a target the server lists', () => {
    target([[theirs]]);

    useUiStore.getState().addTarget(theirs);

    expect(selected()).toEqual([theirs]);
  });

  it('does not add a target the server does not list', () => {
    target([[theirs]]);

    useUiStore.getState().addTarget(hexproof);
    useUiStore.getState().addTarget(opponent);

    expect(selected()).toEqual([]);
  });

  it('does not add more targets than the spell has', () => {
    target([[theirs, mine]]);

    useUiStore.getState().addTarget(theirs);
    useUiStore.getState().addTarget(mine);

    expect(selected()).toEqual([theirs]);
  });

  it('checks each target against the list for its place', () => {
    target([[mine], [theirs]]);

    useUiStore.getState().addTarget(theirs);
    expect(selected()).toEqual([]);

    useUiStore.getState().addTarget(mine);
    useUiStore.getState().addTarget(theirs);
    expect(selected()).toEqual([mine, theirs]);
  });

  it('removes the later targets with an earlier one when they are not legal one place up', () => {
    target([[mine], [theirs]]);
    useUiStore.getState().addTarget(mine);
    useUiStore.getState().addTarget(theirs);

    useUiStore.getState().removeTarget(mine);

    expect(selected()).toEqual([]);
  });

  it('keeps the later targets that are legal one place up', () => {
    target([[mine, theirs], [mine, theirs]]);
    useUiStore.getState().addTarget(mine);
    useUiStore.getState().addTarget(theirs);

    useUiStore.getState().removeTarget(mine);

    expect(selected()).toEqual([theirs]);
  });

  it('adds every target when the server sent no lists', () => {
    target();

    useUiStore.getState().addTarget(hexproof);

    expect(selected()).toEqual([hexproof]);
  });
});
