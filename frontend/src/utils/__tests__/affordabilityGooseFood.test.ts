import { describe, expect, it } from 'vitest';
import { makeAffordabilityCheck } from '../affordability';
import { LegalActionType } from '@/types/enums';
import type { LegalAction } from '@/types/models';
import {
  eatFood, EMPTY, FOOD_A, FOOD_B, FOREST_A, FOREST_B, forest, goose, GOOSE_A, GOOSE_B, TWO_GENERIC,
} from './gooseFoodFixtures';

const SPELL_ID = 1;
const TWO_MANA_SPELL: LegalAction = { actionType: LegalActionType.CAST_SPELL, objectId: SPELL_ID, manaCost: TWO_GENERIC };

describe('affordability with Gilded Goose and Food', () => {
  it('shows the only Food as unaffordable with one land and a Goose', () => {
    const food = eatFood(FOOD_A);
    const isAffordable = makeAffordabilityCheck(EMPTY, [forest(FOREST_A), goose(GOOSE_A, [FOOD_A]), food]);

    expect(isAffordable(TWO_GENERIC, food)).toBe(false);
  });

  it('shows the Food as affordable when two lands pay for it', () => {
    expect(makeAffordabilityCheck(EMPTY, [forest(FOREST_A), forest(FOREST_B), goose(GOOSE_A, [FOOD_A])])(TWO_GENERIC, eatFood(FOOD_A))).toBe(true);
  });

  it('shows a Food as affordable when the Goose can sacrifice another Food', () => {
    const foodA = eatFood(FOOD_A);
    const foodB = eatFood(FOOD_B);
    const actions = [forest(FOREST_A), goose(GOOSE_A, [FOOD_A, FOOD_B]), foodA, foodB];
    const isAffordable = makeAffordabilityCheck(EMPTY, actions);

    expect(isAffordable(TWO_GENERIC, foodA)).toBe(true);
    expect(isAffordable(TWO_GENERIC, foodB)).toBe(true);
  });

  it('does not count one Food for two Geese', () => {
    const geese = [goose(GOOSE_A, [FOOD_A]), goose(GOOSE_B, [FOOD_A])];

    expect(makeAffordabilityCheck(EMPTY, geese)(TWO_GENERIC, TWO_MANA_SPELL)).toBe(false);
    expect(makeAffordabilityCheck(EMPTY, [...geese, forest(FOREST_A)])(TWO_GENERIC, TWO_MANA_SPELL)).toBe(true);
  });

  it('counts a Food each for two Geese', () => {
    const geese = [goose(GOOSE_A, [FOOD_A, FOOD_B]), goose(GOOSE_B, [FOOD_A, FOOD_B])];

    expect(makeAffordabilityCheck(EMPTY, geese)(TWO_GENERIC, TWO_MANA_SPELL)).toBe(true);
    expect(makeAffordabilityCheck(EMPTY, [...geese, eatFood(FOOD_A)])(TWO_GENERIC, eatFood(FOOD_A))).toBe(false);
  });
});
