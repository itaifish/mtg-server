import { describe, expect, it } from 'vitest';
import { LegalActionType } from '@/types/enums';
import { playOptions, targetCostNote } from '../playOptions';
import type { PlayOption } from '../playOptions';
import { ME } from './gameA11yFixtures';
import { COST_NOTE, disputeActions, disputeGame } from './targetCostFixtures';

const THREE_ISLANDS = 3;

function castOption(islands: number): PlayOption {
  const option = playOptions(disputeGame(), disputeActions(islands), ME)
    .find((candidate) => candidate.kind === LegalActionType.CAST_SPELL);
  if (!option) throw new Error('no cast option');
  return option;
}

describe('playOptions with a cost that depends on the targets', () => {
  it('counts a spell as affordable when only the lower cost can be paid', () => {
    expect(castOption(1).affordable).toBe(true);
  });

  it('counts a spell as affordable when the full cost can be paid', () => {
    expect(castOption(THREE_ISLANDS).affordable).toBe(true);
  });

  it('counts a spell as not affordable when no cost can be paid', () => {
    expect(castOption(0).affordable).toBe(false);
  });

  it('reads the note about the lower cost from the cast action', () => {
    expect(targetCostNote(castOption(1))).toBe(COST_NOTE);
  });
});
