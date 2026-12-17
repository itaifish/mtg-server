import { describe, expect, it } from 'vitest';
import { manaAbilitiesPayingFor, manaAbilitySacrifice, sacrificeCandidatesFor } from '../abilityManaSources';
import {
  eatFood, FOOD_A, FOOD_B, FOREST_A, forest, goose, GOOSE_A, GOOSE_MANA_INDEX, permanent,
} from './gooseFoodFixtures';

const FOOD_C = 32;
const SPELL_ID = 1;
const FOOD_TYPES = ['Artifact'];
const GOOSE = goose(GOOSE_A, [FOOD_C, FOOD_A, FOOD_B]);

describe('sacrificeCandidatesFor', () => {
  it('leaves out the object the mana pays for', () => {
    expect(sacrificeCandidatesFor(GOOSE, FOOD_A)).toEqual([FOOD_B, FOOD_C]);
    expect(sacrificeCandidatesFor(goose(GOOSE_A, [FOOD_A]), FOOD_A)).toEqual([]);
  });

  it('puts a tapped permanent first and then the oldest', () => {
    const battlefield = [
      permanent(FOOD_A, 'Food', FOOD_TYPES),
      permanent(FOOD_B, 'Food', FOOD_TYPES),
      permanent(FOOD_C, 'Food', FOOD_TYPES, true),
    ];

    expect(sacrificeCandidatesFor(GOOSE, undefined, battlefield)).toEqual([FOOD_C, FOOD_A, FOOD_B]);
    expect(sacrificeCandidatesFor(GOOSE, undefined)).toEqual([FOOD_A, FOOD_B, FOOD_C]);
  });

  it('is empty for an ability that lists no candidates', () => {
    expect(sacrificeCandidatesFor(forest(FOREST_A), FOOD_A)).toEqual([]);
  });
});

describe('manaAbilitiesPayingFor', () => {
  it('takes the activated Food out of what the Goose may sacrifice', () => {
    const land = forest(FOREST_A);
    const [keptLand, keptGoose] = manaAbilitiesPayingFor(eatFood(FOOD_A), [land, GOOSE]);

    expect(keptLand).toBe(land);
    expect(keptGoose).toEqual(goose(GOOSE_A, [FOOD_B, FOOD_C]));
  });

  it('keeps every candidate for a spell', () => {
    expect(manaAbilitiesPayingFor(null, [GOOSE])).toEqual([goose(GOOSE_A, [FOOD_A, FOOD_B, FOOD_C])]);
  });
});

describe('manaAbilitySacrifice', () => {
  const activation = { legalActions: [forest(FOREST_A), GOOSE], objectId: GOOSE_A, abilityIndex: GOOSE_MANA_INDEX };

  it('sends nothing when no spell or ability is being paid for', () => {
    expect(manaAbilitySacrifice(activation)).toEqual({});
  });

  it('names the object paid for and another permanent to sacrifice', () => {
    expect(manaAbilitySacrifice({ ...activation, payingFor: FOOD_A })).toEqual({ payingFor: FOOD_A, chosenPermanent: FOOD_B });
    expect(manaAbilitySacrifice({ ...activation, payingFor: SPELL_ID })).toEqual({ payingFor: SPELL_ID, chosenPermanent: FOOD_A });
  });

  it('sends the permanent the payment plan chose', () => {
    expect(manaAbilitySacrifice({ ...activation, payingFor: FOOD_A, chosenPermanent: FOOD_C }))
      .toEqual({ payingFor: FOOD_A, chosenPermanent: FOOD_C });
  });

  it('never sends the object paid for as the permanent to sacrifice', () => {
    expect(manaAbilitySacrifice({ ...activation, payingFor: FOOD_A, chosenPermanent: FOOD_A }))
      .toEqual({ payingFor: FOOD_A, chosenPermanent: FOOD_B });
    expect(manaAbilitySacrifice({
      legalActions: [goose(GOOSE_A, [FOOD_A])], objectId: GOOSE_A, abilityIndex: GOOSE_MANA_INDEX, payingFor: FOOD_A,
    })).toEqual({ payingFor: FOOD_A });
  });

  it('names only the object paid for when the ability sacrifices nothing', () => {
    expect(manaAbilitySacrifice({ ...activation, objectId: FOREST_A, abilityIndex: 0, payingFor: FOOD_A }))
      .toEqual({ payingFor: FOOD_A });
  });
});
