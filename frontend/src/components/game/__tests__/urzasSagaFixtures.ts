import { LegalActionType } from '@/types/enums';
import type { LegalAction, ManaPoolInfo } from '@/types/models';

export const SAGA = 70;
export const WASTES_A = 71;
export const WASTES_B = 72;
export const CONSTRUCT_INDEX = 1;
export const CONSTRUCT_COST = ['{2}'];

export function colorlessPool(colorless: number): ManaPoolInfo {
  const none = { unrestricted: 0 };
  return { white: none, blue: none, black: none, red: none, green: none, colorless: { unrestricted: colorless } };
}

export function tapForColorless(objectId: number): LegalAction {
  return { actionType: LegalActionType.ACTIVATE_MANA_ABILITY, objectId, abilityIndex: 0, manaProduced: colorlessPool(1) };
}

/** Urza's Saga chapter II: "{2}, {T}: Create a Construct token." */
export const MAKE_CONSTRUCT: LegalAction = {
  actionType: LegalActionType.ACTIVATE_ABILITY,
  objectId: SAGA,
  abilityIndex: CONSTRUCT_INDEX,
  manaCost: CONSTRUCT_COST,
  costs: [{ kind: 'TAP', description: '{T}' }],
  description: '{2}, {T}: Create token',
};

export const PASS: LegalAction = { actionType: LegalActionType.PASS_PRIORITY };
