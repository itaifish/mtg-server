import { describe, expect, it } from 'vitest';
import { decisionSource, nextAskingAbility } from './askingAbility';
import type { GetGameStateResponse, PendingDecisionInfo, StackEntryInfo } from '@/types/api';
import { IN_GAME, ME } from '../__tests__/gameA11yFixtures';

const SAGA = "Urza's Saga";
const SAGA_ABILITY: StackEntryInfo = { name: `${SAGA} ability`, controller: ME, objectId: 61, abilityText: '{2}, {T}: Create a Construct' };
const OTHER_SPELL: StackEntryInfo = { name: 'Giant Growth', controller: ME, objectId: 51 };
const PROMPT = 'Choose a permanent you control';

function asked(prompt: string, sourceName?: string): PendingDecisionInfo {
  return { playerId: ME, prompt, decision: { yesNo: {} }, sourceName };
}

function state(stack: StackEntryInfo[], pendingDecision?: PendingDecisionInfo): GetGameStateResponse {
  return { ...IN_GAME, stack, pendingDecision };
}

describe('nextAskingAbility', () => {
  it('is the ability that left the stack as the decision appeared', () => {
    const before = state([OTHER_SPELL, SAGA_ABILITY]);
    const after = state([OTHER_SPELL], asked(PROMPT, SAGA));

    expect(nextAskingAbility(before, after, null)).toBe(SAGA_ABILITY);
  });

  it('stays while the same resolution asks again', () => {
    const first = state([], asked(PROMPT, SAGA));
    const second = state([], asked('Choose a card', SAGA));

    expect(nextAskingAbility(first, second, SAGA_ABILITY)).toBe(SAGA_ABILITY);
  });

  it('is nothing for a choice of a cast, which leaves the stack as it was', () => {
    const before = state([OTHER_SPELL]);
    const after = state([OTHER_SPELL], asked('Exile a blue card from your hand rather than pay the mana cost?', 'Force of Will'));

    expect(nextAskingAbility(before, after, SAGA_ABILITY)).toBeNull();
  });

  it('is nothing when a spell left the stack', () => {
    const before = state([OTHER_SPELL]);
    const after = state([], asked(PROMPT, OTHER_SPELL.name));

    expect(nextAskingAbility(before, after, null)).toBeNull();
  });

  it('is nothing once no decision waits', () => {
    expect(nextAskingAbility(state([SAGA_ABILITY]), state([]), SAGA_ABILITY)).toBeNull();
  });

  it('is nothing when the client saw no earlier state of the game', () => {
    const after = state([], asked(PROMPT, SAGA));

    expect(nextAskingAbility(null, after, null)).toBeNull();
    expect(nextAskingAbility({ ...state([SAGA_ABILITY]), gameId: 'another-game' }, after, null)).toBeNull();
  });
});

describe('decisionSource', () => {
  it('adds the text of the ability the client saw ask', () => {
    expect(decisionSource(asked(PROMPT, SAGA), SAGA_ABILITY)).toEqual({ name: SAGA, abilityText: SAGA_ABILITY.abilityText });
  });

  it('names the card alone when the ability that left belongs to another card', () => {
    expect(decisionSource(asked(PROMPT, 'Simic Growth Chamber'), SAGA_ABILITY)).toEqual({ name: 'Simic Growth Chamber' });
  });

  it('names the card alone when the client saw no ability leave', () => {
    expect(decisionSource(asked(PROMPT, SAGA), null)).toEqual({ name: SAGA });
  });

  it('is nothing when the prompt already names the card', () => {
    const prompt = `Choose targets for ${SAGA}: create a Construct`;

    expect(decisionSource(asked(prompt, SAGA), SAGA_ABILITY)).toBeUndefined();
  });

  it('is nothing when the server names no card', () => {
    expect(decisionSource(asked(PROMPT), SAGA_ABILITY)).toBeUndefined();
  });
});
