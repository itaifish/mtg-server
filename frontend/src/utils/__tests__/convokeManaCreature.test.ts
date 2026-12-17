import { describe, expect, it } from 'vitest';
import { canPayWithConvokeMana, maxXWithConvokeMana, nextManaTap, UNNAMED_PURPOSE } from '../manaPayment';
import type { ConvokeMana } from '../manaPayment';
import { LegalActionType, ManaType } from '@/types/enums';
import type { LegalAction } from '@/types/models';
import {
  EMPTY, FOOD_A, FOREST_A, FOREST_B, FOREST_C, forest, goose, GOOSE_A, pool, TAP,
} from './gooseFoodFixtures';

const HALFLING = 40;
const ELF = 41;
const TOWER = 50;
const CHORD = ['{X}', '{G}', '{G}', '{G}'];
const FORESTS = [forest(FOREST_A), forest(FOREST_B), forest(FOREST_C)];
const NO_X = { x: 0, phyrexianLife: 0, purpose: UNNAMED_PURPOSE };

/** Delighted Halfling: "{T}: Add {C}." */
const HALFLING_MANA: LegalAction = {
  actionType: LegalActionType.ACTIVATE_MANA_ABILITY,
  objectId: HALFLING,
  abilityIndex: 0,
  manaProduced: pool({ colorless: 1 }),
  costs: [TAP],
};
const HALFLING_CONVOKE: ConvokeMana = [{ objectId: HALFLING, mana: [ManaType.GREEN] }];
const ELF_CONVOKE: ConvokeMana = [{ objectId: ELF, mana: [ManaType.GREEN] }];

describe('a creature that taps for mana and can be tapped for convoke', () => {
  it('counts Delighted Halfling once, so three Forests and the Halfling cast Chord for X=1', () => {
    expect(maxXWithConvokeMana(CHORD, EMPTY, [...FORESTS, HALFLING_MANA], HALFLING_CONVOKE, NO_X)).toBe(1);
  });

  it('counts a creature with no mana ability beside the mana creature', () => {
    const creatures = [...HALFLING_CONVOKE, ...ELF_CONVOKE];

    expect(maxXWithConvokeMana(CHORD, EMPTY, [...FORESTS, HALFLING_MANA], creatures, NO_X)).toBe(2);
  });

  it('finds no payment for X=2 with three Forests and the Halfling', () => {
    const choices = { ...NO_X, x: 2 };

    expect(nextManaTap(CHORD, EMPTY, [...FORESTS, HALFLING_MANA], choices, HALFLING_CONVOKE)).toBeUndefined();
    expect(nextManaTap(CHORD, EMPTY, [...FORESTS, HALFLING_MANA], { ...NO_X, x: 1 }, HALFLING_CONVOKE)).toBeDefined();
  });

  it('counts Gilded Goose once, and convokes with it before it sacrifices a Food', () => {
    const gooseMana = goose(GOOSE_A, [FOOD_A]);
    const gooseConvoke: ConvokeMana = [{ objectId: GOOSE_A, mana: [ManaType.GREEN] }];

    expect(maxXWithConvokeMana(CHORD, EMPTY, [...FORESTS, gooseMana], gooseConvoke, NO_X)).toBe(1);
    const plan = nextManaTap(CHORD, pool({ green: 2 }), [forest(FOREST_C), gooseMana], { ...NO_X, x: 1 }, gooseConvoke);
    expect(plan).toEqual({ ability: forest(FOREST_C) });
    expect(canPayWithConvokeMana(CHORD, pool({ green: 3 }), gooseConvoke, { ...NO_X, x: 1 })).toBe(true);
  });

  it('counts all the mana of a land that taps for more than one', () => {
    const tower: LegalAction = { ...forest(TOWER), manaProduced: pool({ colorless: 3 }) };

    expect(maxXWithConvokeMana(CHORD, EMPTY, [...FORESTS, tower], [], NO_X)).toBe(3);
  });
});
