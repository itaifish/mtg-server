import { LegalActionType } from '@/types/enums';
import type { PermanentInfo } from '@/types/api';
import type { AbilityCostInfo, LegalAction, ManaPoolInfo } from '@/types/models';

export const FOREST_A = 10;
export const FOREST_B = 11;
export const FOREST_C = 12;
export const GOOSE_A = 20;
export const GOOSE_B = 21;
export const FOOD_A = 30;
export const FOOD_B = 31;
export const GOOSE_MANA_INDEX = 1;
export const FOOD_ABILITY_INDEX = 0;
export const PLAYER = 'p1';

export const TAP: AbilityCostInfo = { kind: 'TAP', description: '{T}' };
export const SACRIFICE_A_FOOD: AbilityCostInfo = { kind: 'SACRIFICE', amount: 1, description: 'Sacrifice a Food' };
const SACRIFICE_THIS: AbilityCostInfo = { kind: 'SACRIFICE_SELF', description: 'Sacrifice this artifact' };

export function pool(amounts: Partial<Record<keyof ManaPoolInfo, number>> = {}): ManaPoolInfo {
  const slot = (key: keyof ManaPoolInfo) => ({ unrestricted: amounts[key] ?? 0 });
  return {
    white: slot('white'),
    blue: slot('blue'),
    black: slot('black'),
    red: slot('red'),
    green: slot('green'),
    colorless: slot('colorless'),
  };
}

export const EMPTY = pool();
export const TWO_GENERIC = ['{2}'];

export function forest(objectId: number): LegalAction {
  return {
    actionType: LegalActionType.ACTIVATE_MANA_ABILITY,
    objectId,
    abilityIndex: 0,
    manaProduced: pool({ green: 1 }),
    costs: [TAP],
  };
}

/** Gilded Goose: "{T}, Sacrifice a Food: Add one mana of any color", here for green. */
export function goose(objectId: number, sacrificeCandidates: number[]): LegalAction {
  return {
    actionType: LegalActionType.ACTIVATE_MANA_ABILITY,
    objectId,
    abilityIndex: GOOSE_MANA_INDEX,
    manaProduced: pool({ green: 1 }),
    costs: [TAP, SACRIFICE_A_FOOD],
    sacrificeCandidates,
  };
}

/** Food: "{2}, {T}, Sacrifice this artifact: You gain 3 life." */
export function eatFood(objectId: number): LegalAction {
  return {
    actionType: LegalActionType.ACTIVATE_ABILITY,
    objectId,
    abilityIndex: FOOD_ABILITY_INDEX,
    manaCost: TWO_GENERIC,
    costs: [TAP, SACRIFICE_THIS],
    description: '{2}, {T}, Sacrifice this artifact: You gain 3 life',
  };
}

export function permanent(objectId: number, name: string, cardTypes: string[], tapped = false): PermanentInfo {
  return {
    objectId,
    name,
    controller: PLAYER,
    owner: PLAYER,
    cardTypes,
    subtypes: [],
    tapped,
    summoningSick: false,
    damageMarked: 0,
    counters: [],
    keywords: [],
  };
}
