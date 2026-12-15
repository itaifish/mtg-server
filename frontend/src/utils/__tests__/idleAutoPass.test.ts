import { describe, expect, it } from 'vitest';
import { GamePhase, LegalActionType } from '@/types/enums';
import type { LegalAction } from '@/types/models';
import { canOnlyPass, emptyCombatDeclaration, shouldSkipStep } from '../idleAutoPass';
import type { SkipStepInput } from '../idleAutoPass';

const RED = ['{R}'];

function action(actionType: LegalActionType, manaCost?: string[]): LegalAction {
  return { actionType, manaCost } as LegalAction;
}

const PASS = action(LegalActionType.PASS_PRIORITY);
const BOLT = action(LegalActionType.CAST_SPELL, RED);
const cannotPay = () => false;
const canPay = () => true;

function input(overrides: Partial<SkipStepInput>): SkipStepInput {
  return {
    actions: [PASS],
    isMyTurn: true,
    stackIsEmpty: true,
    phase: GamePhase.UPKEEP,
    phaseStops: [],
    isAffordable: canPay,
    creaturesAttacking: false,
    ...overrides,
  };
}

describe('canOnlyPass', () => {
  it('is true for pass, concede and mana abilities', () => {
    expect(canOnlyPass([PASS, action(LegalActionType.CONCEDE), action(LegalActionType.ACTIVATE_MANA_ABILITY)])).toBe(true);
  });

  it('is false when a land can be played', () => {
    expect(canOnlyPass([PASS, action(LegalActionType.PLAY_LAND)])).toBe(false);
  });

  it('is false when the player cannot pass', () => {
    expect(canOnlyPass([action(LegalActionType.CONCEDE)])).toBe(false);
  });

  it('ignores a spell the player cannot pay for', () => {
    expect(canOnlyPass([PASS, BOLT], cannotPay)).toBe(true);
    expect(canOnlyPass([PASS, BOLT], canPay)).toBe(false);
  });
});

describe('emptyCombatDeclaration', () => {
  const BLOCK = [PASS, action(LegalActionType.DECLARE_BLOCKERS)];
  const ATTACK = [PASS, action(LegalActionType.DECLARE_ATTACKERS)];
  const bear = { controller: 'bob', cardTypes: ['Creature'], tapped: false, summoningSick: false };
  const land = { controller: 'bob', cardTypes: ['Land'], tapped: false, summoningSick: false };

  it('answers blockers when the defender controls no untapped creature', () => {
    expect(emptyCombatDeclaration(BLOCK, [{ ...bear, tapped: true }, land], 'bob')).toBe('blockers');
  });

  it('leaves blocking to the defender who has a creature', () => {
    expect(emptyCombatDeclaration(BLOCK, [bear], 'bob')).toBeNull();
  });

  it('answers attackers when every creature entered this turn without haste', () => {
    expect(emptyCombatDeclaration(ATTACK, [{ ...bear, summoningSick: true }], 'bob')).toBe('attackers');
  });

  it('leaves attacking to a player with a hasty creature', () => {
    expect(emptyCombatDeclaration(ATTACK, [{ ...bear, summoningSick: true, keywords: ['Haste'] }], 'bob')).toBeNull();
  });

  it('is null when nobody asked about combat', () => {
    expect(emptyCombatDeclaration([PASS], [], 'bob')).toBeNull();
  });
});

describe('shouldSkipStep', () => {
  it('skips the opponent turn while the stack is empty, even with an instant ready', () => {
    expect(shouldSkipStep(input({ actions: [PASS, BOLT], isMyTurn: false }))).toBe(true);
  });

  it('stops when the opponent puts something on the stack and the player can respond', () => {
    expect(shouldSkipStep(input({ actions: [PASS, BOLT], isMyTurn: false, stackIsEmpty: false }))).toBe(false);
  });

  it('always stops to declare blockers', () => {
    expect(shouldSkipStep(input({ actions: [PASS, action(LegalActionType.DECLARE_BLOCKERS)], isMyTurn: false }))).toBe(false);
  });

  it('stops in a step marked as a stop', () => {
    expect(shouldSkipStep(input({ isMyTurn: false, phaseStops: [GamePhase.UPKEEP] }))).toBe(false);
  });

  it('stops in the player main phase only when there is something they can do', () => {
    const main = GamePhase.PRECOMBAT_MAIN;
    expect(shouldSkipStep(input({ phase: main }))).toBe(true);
    expect(shouldSkipStep(input({ phase: main, actions: [PASS, BOLT] }))).toBe(false);
    expect(shouldSkipStep(input({ phase: main, actions: [PASS, BOLT], isAffordable: cannotPay }))).toBe(true);
  });

  it('skips the other steps of the player turn while the stack is empty', () => {
    expect(shouldSkipStep(input({ actions: [PASS, BOLT], phase: GamePhase.END_STEP }))).toBe(true);
  });

  it('stops after blocks so the attacker can use a combat trick', () => {
    const blockers = input({ actions: [PASS, BOLT], phase: GamePhase.DECLARE_BLOCKERS, creaturesAttacking: true });
    expect(shouldSkipStep(blockers)).toBe(false);
    expect(shouldSkipStep({ ...blockers, creaturesAttacking: false })).toBe(true);
  });

  it('stops for a spell on the stack during the player turn', () => {
    expect(shouldSkipStep(input({ actions: [PASS, BOLT], stackIsEmpty: false }))).toBe(false);
  });
});
