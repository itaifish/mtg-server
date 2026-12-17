import { describe, expect, it } from 'vitest';
import {
  canPayManaCost,
  canPayWithConvokeMana,
  maxX,
  maxXWithConvokeMana,
  nextManaTap,
} from '../manaPayment';
import type { ConvokeMana } from '../manaPayment';
import type { LegalAction, ManaPoolInfo } from '@/types/models';
import { LegalActionType } from '@/types/enums';
import { ManaType } from '@/types/enums';
import { convokeCreatures, hasConvoke } from '../convoke';
import type { PermanentInfo } from '@/types/api';

function pool(green: number): ManaPoolInfo {
  return {
    white: { unrestricted: 0 },
    blue: { unrestricted: 0 },
    black: { unrestricted: 0 },
    red: { unrestricted: 0 },
    green: { unrestricted: green },
    colorless: { unrestricted: 0 },
  };
}

function creature(objectId: number, controller: string, tapped = false): PermanentInfo {
  return {
    objectId,
    name: `Creature ${objectId}`,
    controller,
    owner: controller,
    cardTypes: ['Creature'],
    subtypes: [],
    tapped,
    summoningSick: false,
    damageMarked: 0,
    counters: [],
    keywords: [],
  };
}

const CHORD = ['{X}', '{G}', '{G}', '{G}'];
const GREEN_CREATURE = { objectId: 20, mana: [ManaType.GREEN] };
const CREATURES: ConvokeMana = [GREEN_CREATURE, { objectId: 21, mana: [ManaType.BLACK] }];

describe('convoke', () => {
  it('reads the keyword from the card text', () => {
    expect(hasConvoke('Convoke (Your creatures can help cast this spell.)\nSearch your library.')).toBe(true);
    expect(hasConvoke('Flying\nWhen this creature enters, create a Food token.')).toBe(false);
  });

  it('counts untapped creatures the player controls, sick or not', () => {
    const battlefield = [
      creature(1, 'p1'),
      creature(2, 'p1', true),
      creature(3, 'p2'),
      { ...creature(4, 'p1'), summoningSick: true },
      { ...creature(5, 'p1'), cardTypes: ['Land'] },
    ];
    expect(convokeCreatures(battlefield, 'p1').map((permanent) => permanent.objectId)).toEqual([1, 4]);
    expect(convokeCreatures(battlefield, null)).toEqual([]);
  });

  it('lets creatures pay X after the lands pay the colored symbols', () => {
    const threeGreen = pool(3);
    expect(maxX(CHORD, threeGreen, { x: 0, phyrexianLife: 0, purpose: { isCreatureSpell: false, isColorlessEldrazi: false, isLegendarySpell: false, isLandAbility: false } }, 4)).toBe(4);
    expect(canPayManaCost(CHORD, threeGreen, { x: 4, phyrexianLife: 0, purpose: { isCreatureSpell: false, isColorlessEldrazi: false, isLegendarySpell: false, isLandAbility: false } }, 4)).toBe(true);
    expect(canPayManaCost(CHORD, threeGreen, { x: 4, phyrexianLife: 0, purpose: { isCreatureSpell: false, isColorlessEldrazi: false, isLegendarySpell: false, isLandAbility: false } })).toBe(false);
  });

  it('does not let a generic-only creature pay a colored symbol', () => {
    expect(canPayManaCost(['{G}'], pool(0), { x: 0, phyrexianLife: 0, purpose: { isCreatureSpell: false, isColorlessEldrazi: false, isLegendarySpell: false, isLandAbility: false } }, 1)).toBe(false);
  });

  it('plans a land to tap for the part convoke cannot pay', () => {
    const forest: LegalAction = {
      actionType: LegalActionType.ACTIVATE_MANA_ABILITY,
      objectId: 10,
      abilityIndex: 0,
      manaProduced: { ...pool(0), green: { unrestricted: 1 } },
    };
    const lands = [forest, { ...forest, objectId: 11 }, { ...forest, objectId: 12 }];
    const choices = { x: 2, phyrexianLife: 0, purpose: { isCreatureSpell: false, isColorlessEldrazi: false, isLegendarySpell: false, isLandAbility: false } };
    expect(lands).toContain(nextManaTap(CHORD, pool(0), lands, choices, CREATURES)?.ability);
    expect(nextManaTap(CHORD, pool(3), [], choices, CREATURES)).toBeUndefined();
  });

  it('lets a green creature pay a green symbol and a black creature pay generic', () => {
    const choices = { x: 1, phyrexianLife: 0, purpose: { isCreatureSpell: false, isColorlessEldrazi: false, isLegendarySpell: false, isLandAbility: false } };
    expect(canPayWithConvokeMana(['{G}'], pool(0), [GREEN_CREATURE], choices)).toBe(true);
    expect(maxXWithConvokeMana(CHORD, pool(2), [], CREATURES, { ...choices, x: 0 })).toBe(1);
  });
});
