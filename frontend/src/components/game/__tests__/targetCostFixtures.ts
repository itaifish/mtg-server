import { LegalActionType, TargetKind } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction, ManaPoolInfo } from '@/types/models';
import { IN_GAME, ME, OPPONENT } from './gameA11yFixtures';

export const DISPUTE = 12;
export const FIRST_ISLAND = 21;
export const PREORDAIN = 51;
export const SILENCE = 52;

export const FULL_COST = ['{2}', '{U}'];
/** CR 601.2f: the cost against a blue spell. The generic symbol keeps its place at zero. */
export const BLUE_SPELL_COST = ['{0}', '{U}'];
export const COST_NOTE = 'Costs {U} with one of these targets: Preordain.';

const NO_MANA = { unrestricted: 0 };

export function bluePool(amount: number): ManaPoolInfo {
  return {
    white: NO_MANA, blue: { unrestricted: amount }, black: NO_MANA, red: NO_MANA, green: NO_MANA, colorless: NO_MANA,
  };
}

export const CAST_DISPUTE: LegalAction = {
  actionType: LegalActionType.CAST_SPELL,
  objectId: DISPUTE,
  manaCost: FULL_COST,
  targetRequirements: [{ validKinds: [TargetKind.SPELL] }],
  targetCosts: [{ targets: [{ object: { objectId: PREORDAIN } }], manaCost: BLUE_SPELL_COST }],
  description: COST_NOTE,
};

function tapIsland(objectId: number): LegalAction {
  return { actionType: LegalActionType.ACTIVATE_MANA_ABILITY, objectId, abilityIndex: 0, manaProduced: bluePool(1) };
}

/** The player holds Mystical Dispute. A blue spell and a white spell are on the stack. */
export function disputeGame(blueInPool = 0): GetGameStateResponse {
  return {
    ...IN_GAME,
    players: IN_GAME.players.map((player) => (
      player.playerId === ME ? { ...player, manaPool: bluePool(blueInPool) } : player
    )),
    hand: [
      { objectId: DISPUTE, name: 'Mystical Dispute', oracleId: 'oracle-dispute', cardTypes: ['Instant'], manaCost: FULL_COST, manaValue: 3 },
    ],
    battlefield: [],
    stack: [
      { name: 'Preordain', controller: OPPONENT, objectId: PREORDAIN },
      { name: 'Silence', controller: OPPONENT, objectId: SILENCE },
    ],
  };
}

/** The cast of Mystical Dispute and one mana ability for each untapped Island. */
export function disputeActions(islands: number): LegalAction[] {
  return [
    { actionType: LegalActionType.PASS_PRIORITY },
    CAST_DISPUTE,
    ...Array.from({ length: islands }, (_, index) => tapIsland(FIRST_ISLAND + index)),
  ];
}
