import { describe, expect, it } from 'vitest';
import { LegalActionType } from '@/types/enums';
import type { BlockOption, LegalAction } from '@/types/models';
import { emptyCombatDeclaration } from '../idleAutoPass';

const ME = 'bob';
const GROUND_ATTACKER = 3;
const PROTECTED_ATTACKER = 4;
const MENACE_ATTACKER = 5;
const THOPTER = 10;
const BEAR = 11;
const ONE = 1;
const MENACE_MINIMUM = 2;
const PASS: LegalAction = { actionType: LegalActionType.PASS_PRIORITY };

function blockWith(blockOptions?: BlockOption[]): LegalAction[] {
  return [PASS, { actionType: LegalActionType.DECLARE_BLOCKERS, blockOptions }];
}

const thopter = { controller: ME, cardTypes: ['Artifact', 'Creature'], tapped: false, summoningSick: false, keywords: ['Flying'] };
const bear = { controller: ME, cardTypes: ['Creature'], tapped: false, summoningSick: false };

describe('emptyCombatDeclaration with the server\'s block options', () => {
  it('skips blocks when a Thopter that blocks only fliers faces a ground attacker', () => {
    const options = [{ attackerId: GROUND_ATTACKER, blockerIds: [], minimumBlockers: ONE }];
    expect(emptyCombatDeclaration(blockWith(options), [thopter], ME)).toBe('blockers');
  });

  it('skips blocks when the only creature cannot block an attacker with protection', () => {
    const options = [{ attackerId: PROTECTED_ATTACKER, blockerIds: [], minimumBlockers: ONE }];
    expect(emptyCombatDeclaration(blockWith(options), [bear], ME)).toBe('blockers');
  });

  it('stops when a creature can legally block', () => {
    const options = [
      { attackerId: PROTECTED_ATTACKER, blockerIds: [], minimumBlockers: ONE },
      { attackerId: GROUND_ATTACKER, blockerIds: [BEAR], minimumBlockers: ONE },
    ];
    expect(emptyCombatDeclaration(blockWith(options), [bear], ME)).toBeNull();
  });

  it('skips blocks when a menace attacker has only one possible blocker', () => {
    const options = [{ attackerId: MENACE_ATTACKER, blockerIds: [BEAR], minimumBlockers: MENACE_MINIMUM }];
    expect(emptyCombatDeclaration(blockWith(options), [bear], ME)).toBe('blockers');
  });

  it('stops when two creatures can block a menace attacker together', () => {
    const options = [{ attackerId: MENACE_ATTACKER, blockerIds: [BEAR, THOPTER], minimumBlockers: MENACE_MINIMUM }];
    expect(emptyCombatDeclaration(blockWith(options), [bear, thopter], ME)).toBeNull();
  });

  it('reads the battlefield for a server that sends no block options', () => {
    expect(emptyCombatDeclaration(blockWith(), [thopter], ME)).toBeNull();
    expect(emptyCombatDeclaration(blockWith(), [{ ...bear, tapped: true }], ME)).toBe('blockers');
  });
});
