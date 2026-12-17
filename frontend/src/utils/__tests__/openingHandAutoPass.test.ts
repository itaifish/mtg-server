import { describe, expect, it } from 'vitest';
import { GamePhase, LegalActionType } from '@/types/enums';
import type { LegalAction } from '@/types/models';
import { canOnlyPass, shouldSkipStep } from '../idleAutoPass';
import type { SkipStepInput } from '../idleAutoPass';

const PASS: LegalAction = { actionType: LegalActionType.PASS_PRIORITY };
const REVEAL: LegalAction = {
  actionType: LegalActionType.REVEAL_OPENING_HAND,
  objectId: 11,
  description: 'Begin the game with Leyline of the Guildpact on the battlefield',
};

function untapInput(overrides: Partial<SkipStepInput> = {}): SkipStepInput {
  return {
    actions: [PASS, REVEAL],
    isMyTurn: true,
    stackIsEmpty: true,
    phase: GamePhase.UNTAP,
    phaseStops: [],
    isAffordable: () => true,
    creaturesAttacking: false,
    ...overrides,
  };
}

describe('opening hand actions and idle auto-pass', () => {
  it('are not a pass-only decision', () => {
    expect(canOnlyPass([PASS, REVEAL])).toBe(false);
  });

  it('stop "Skip idle steps" on the player turn', () => {
    expect(shouldSkipStep(untapInput())).toBe(false);
  });

  it('stop "Skip idle steps" on the opponent turn too', () => {
    expect(shouldSkipStep(untapInput({ isMyTurn: false }))).toBe(false);
  });
});
