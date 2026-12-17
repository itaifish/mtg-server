import { describe, expect, it } from 'vitest';
import type { GetGameStateResponse, StackEntryInfo } from '@/types/api';
import { GameStatus } from '@/types/enums';
import { nextResolvingSource } from '../resolvingSource';

const GROWTH_CHAMBER: StackEntryInfo = {
  name: 'Simic Growth Chamber ability',
  controller: 'p1',
  abilityText: "When this land enters, return a land you control to its owner's hand.",
};
const AMULET: StackEntryInfo = { name: 'Amulet of Vigor ability', controller: 'p1' };
const MANAMORPHOSE: StackEntryInfo = { name: 'Manamorphose', controller: 'p1', objectId: 9 };
const DECISION = { playerId: 'p1', prompt: 'Choose a permanent you control', decision: { yesNo: {} } };

function state(stack: StackEntryInfo[], pending = false, gameId = 'g1'): GetGameStateResponse {
  return {
    gameId,
    status: GameStatus.IN_PROGRESS,
    players: [],
    turnNumber: 3,
    actionCount: 10,
    stack,
    ...(pending ? { pendingDecision: DECISION } : {}),
  } as GetGameStateResponse;
}

describe('nextResolvingSource', () => {
  it('is the top of the stack that left as the decision appeared', () => {
    expect(nextResolvingSource(state([AMULET, GROWTH_CHAMBER]), state([AMULET], true), null)).toBe(GROWTH_CHAMBER);
  });

  it('stays while the same resolution asks another question', () => {
    expect(nextResolvingSource(state([], true), state([], true), GROWTH_CHAMBER)).toBe(GROWTH_CHAMBER);
  });

  it('is null when nothing is pending', () => {
    expect(nextResolvingSource(state([GROWTH_CHAMBER]), state([]), null)).toBeNull();
  });

  it('is the spell on top of the stack, which stays there while it asks', () => {
    expect(nextResolvingSource(state([MANAMORPHOSE]), state([MANAMORPHOSE], true), null)).toBe(MANAMORPHOSE);
  });

  it('is null when the stack is empty and no resolution was seen', () => {
    expect(nextResolvingSource(state([]), state([], true), GROWTH_CHAMBER)).toBeNull();
  });

  it('does not carry a source across games', () => {
    expect(nextResolvingSource(state([GROWTH_CHAMBER], false, 'g0'), state([], true), GROWTH_CHAMBER)).toBeNull();
  });
});
