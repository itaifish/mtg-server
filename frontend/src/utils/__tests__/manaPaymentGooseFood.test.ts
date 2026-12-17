import { describe, expect, it } from 'vitest';
import { nextManaAbilityToTap, nextManaTap } from '../manaPayment';
import {
  EMPTY, FOOD_A, FOOD_B, FOREST_A, forest, goose, GOOSE_A, GOOSE_B, pool, TWO_GENERIC,
} from './gooseFoodFixtures';

const ONE_GENERIC = ['{1}'];

describe('mana abilities that sacrifice a permanent the player chooses', () => {
  it('does not count one Food for two Geese', () => {
    const geese = [goose(GOOSE_A, [FOOD_A]), goose(GOOSE_B, [FOOD_A])];

    expect(nextManaAbilityToTap(TWO_GENERIC, EMPTY, geese)).toBeUndefined();
    expect(nextManaAbilityToTap(ONE_GENERIC, EMPTY, geese)).toBeDefined();
  });

  it('pays {2} with two Geese that have a Food each', () => {
    const geese = [goose(GOOSE_A, [FOOD_A, FOOD_B]), goose(GOOSE_B, [FOOD_A, FOOD_B])];
    const first = nextManaTap(TWO_GENERIC, EMPTY, geese);

    expect(first).toEqual({ ability: geese[0], chosenPermanent: FOOD_A });
    const second = nextManaTap(TWO_GENERIC, pool({ green: 1 }), [goose(GOOSE_B, [FOOD_B])]);
    expect(second).toEqual({ ability: goose(GOOSE_B, [FOOD_B]), chosenPermanent: FOOD_B });
  });

  it('leaves the first Goose a Food that the second Goose cannot take', () => {
    const geese = [goose(GOOSE_A, [FOOD_A, FOOD_B]), goose(GOOSE_B, [FOOD_A])];
    const first = nextManaTap(TWO_GENERIC, EMPTY, geese);

    expect(first?.ability.objectId === GOOSE_A ? first.chosenPermanent : FOOD_B).toBe(FOOD_B);
    expect(first?.ability.objectId === GOOSE_B ? first.chosenPermanent : FOOD_A).toBe(FOOD_A);
  });

  it('does not use a Goose with no Food left to sacrifice', () => {
    expect(nextManaAbilityToTap(ONE_GENERIC, EMPTY, [goose(GOOSE_A, [])])).toBeUndefined();
    expect(nextManaAbilityToTap(TWO_GENERIC, EMPTY, [forest(FOREST_A), goose(GOOSE_A, [])])).toBeUndefined();
  });

  it('names no permanent for a land', () => {
    expect(nextManaTap(ONE_GENERIC, EMPTY, [forest(FOREST_A)])).toEqual({ ability: forest(FOREST_A) });
  });

  it('lets the server pick for a Goose from a server that lists no candidates', () => {
    const oldGoose = { ...goose(GOOSE_A, [FOOD_A]), sacrificeCandidates: undefined };

    expect(nextManaTap(ONE_GENERIC, EMPTY, [oldGoose])).toEqual({ ability: oldGoose });
  });
});
