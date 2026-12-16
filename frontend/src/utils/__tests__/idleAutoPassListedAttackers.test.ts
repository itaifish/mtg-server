import { describe, expect, it } from 'vitest';
import { LegalActionType } from '@/types/enums';
import type { LegalAction } from '@/types/models';
import { emptyCombatDeclaration } from '../idleAutoPass';

const ME = 'bob';
const WALL = 7;
const PASS: LegalAction = { actionType: LegalActionType.PASS_PRIORITY };

function attackWith(attackers?: number[]): LegalAction[] {
  return [PASS, { actionType: LegalActionType.DECLARE_ATTACKERS, attackers }];
}

const wall = { controller: ME, cardTypes: ['Creature'], tapped: false, summoningSick: false, keywords: ['Defender'] };
const newElf = { controller: ME, cardTypes: ['Creature'], tapped: false, summoningSick: true };

describe('emptyCombatDeclaration with the server\'s list of attackers', () => {
  it('answers attackers when the list is empty, though an untapped creature with defender is out', () => {
    expect(emptyCombatDeclaration(attackWith([]), [wall], ME)).toBe('attackers');
  });

  it('leaves attacking to the player when the list has a creature the client would rule out', () => {
    expect(emptyCombatDeclaration(attackWith([WALL]), [newElf], ME)).toBeNull();
  });

  it('reads the battlefield for a server that sends no list', () => {
    expect(emptyCombatDeclaration(attackWith(), [wall], ME)).toBeNull();
    expect(emptyCombatDeclaration(attackWith(), [newElf], ME)).toBe('attackers');
  });
});
