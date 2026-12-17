import { describe, expect, it } from 'vitest';
import {
  manaAbilityCostText, manaAbilitySacrifice, sacrificeCandidateLabels,
} from '../abilityManaSources';
import {
  FOOD_A, FOOD_B, FOREST_A, GOOSE_A, GOOSE_MANA_INDEX, forest, goose, permanent,
} from './gooseFoodFixtures';

const BATTLEFIELD = [
  permanent(GOOSE_A, 'Gilded Goose', ['Creature']),
  permanent(FOOD_A, 'Food', ['Artifact']),
  permanent(FOOD_B, 'Food', ['Artifact'], true),
];

describe('manaAbilitySacrifice with nothing being paid for', () => {
  const activation = {
    legalActions: [forest(FOREST_A), goose(GOOSE_A, [FOOD_A, FOOD_B])],
    objectId: GOOSE_A,
    abilityIndex: GOOSE_MANA_INDEX,
    battlefield: BATTLEFIELD,
  };

  it('keeps the permanent the player chose', () => {
    expect(manaAbilitySacrifice({ ...activation, chosenPermanent: FOOD_A })).toEqual({ chosenPermanent: FOOD_A });
  });

  it('drops a choice that is not a candidate', () => {
    expect(manaAbilitySacrifice({ ...activation, chosenPermanent: GOOSE_A })).toEqual({});
  });
});

describe('sacrificeCandidateLabels', () => {
  it('names a lone Food by name', () => {
    expect(sacrificeCandidateLabels([FOOD_A], BATTLEFIELD)).toEqual([{ objectId: FOOD_A, label: 'Food' }]);
  });

  it('tells two Foods apart and marks the tapped one', () => {
    expect(sacrificeCandidateLabels([FOOD_A, FOOD_B], BATTLEFIELD)).toEqual([
      { objectId: FOOD_A, label: `Food #${FOOD_A}` },
      { objectId: FOOD_B, label: `Food #${FOOD_B}, tapped` },
    ]);
  });

  it('falls back to the object number for a permanent it cannot see', () => {
    expect(sacrificeCandidateLabels([FOOD_A], [])).toEqual([{ objectId: FOOD_A, label: `#${FOOD_A}` }]);
  });
});

describe('manaAbilityCostText', () => {
  it('names the one permanent the ability sacrifices', () => {
    expect(manaAbilityCostText(goose(GOOSE_A, [FOOD_A]), [{ objectId: FOOD_A, label: 'Food' }]))
      .toBe('{T}, Sacrifice Food');
  });

  it('keeps the printed cost when the player has a choice', () => {
    const candidates = sacrificeCandidateLabels([FOOD_A, FOOD_B], BATTLEFIELD);
    expect(manaAbilityCostText(goose(GOOSE_A, [FOOD_A, FOOD_B]), candidates)).toBe('{T}, Sacrifice a Food');
  });

  it('is empty for an ability with no costs listed', () => {
    expect(manaAbilityCostText({ ...forest(FOREST_A), costs: undefined }, [])).toBe('');
  });
});
