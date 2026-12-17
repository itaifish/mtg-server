import { describe, expect, it } from 'vitest';
import { CastWay, LegalActionType } from '@/types/enums';
import type { LegalAction } from '@/types/models';
import { playOptions } from '../playOptions';
import { otherAlternativeCosts } from '../alternativeCost';
import { ME } from './gameA11yFixtures';
import { DISPUTE, disputeGame } from './targetCostFixtures';

const PITCH_COST = { castWay: CastWay.PITCH, manaCost: [] };
const BESTOW_COST = { castWay: CastWay.BESTOW, manaCost: ['{R}'] };

function castDispute(alternativeCosts?: LegalAction['alternativeCosts']): LegalAction[] {
  return [
    { actionType: LegalActionType.PASS_PRIORITY },
    { actionType: LegalActionType.CAST_SPELL, objectId: DISPUTE, manaCost: ['{2}', '{U}'], alternativeCosts },
  ];
}

function affordable(actions: LegalAction[]): boolean | undefined {
  return playOptions(disputeGame(), actions, ME).find((option) => option.kind === LegalActionType.CAST_SPELL)?.affordable;
}

describe('playOptions with an alternative cost', () => {
  it('counts a card as affordable when a listed alternative cost needs no mana', () => {
    expect(affordable(castDispute([PITCH_COST]))).toBe(true);
  });

  it('counts it as not affordable when neither cost can be paid', () => {
    expect(affordable(castDispute())).toBe(false);
    expect(affordable(castDispute([BESTOW_COST]))).toBe(false);
  });
});

describe('otherAlternativeCosts', () => {
  it('lists every alternative cost but bestow, which the overlay asks about in a separate step', () => {
    expect(otherAlternativeCosts(castDispute([PITCH_COST, BESTOW_COST]), DISPUTE)).toEqual([PITCH_COST]);
  });

  it('is empty for a card with no cast action', () => {
    expect(otherAlternativeCosts(castDispute([PITCH_COST]), undefined)).toEqual([]);
  });
});
