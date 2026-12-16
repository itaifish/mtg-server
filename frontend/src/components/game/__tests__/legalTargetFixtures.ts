import { objectTarget, playerTarget } from '@/types/actions';
import { LegalActionType, TargetKind } from '@/types/enums';
import type { GetGameStateResponse, PermanentInfo } from '@/types/api';
import type { LegalAction, ManaPoolInfo } from '@/types/models';
import { IN_GAME, ME, OPPONENT } from './gameA11yFixtures';

export const BOLT = 12;
export const PHOENIX = 13;
export const MY_BEARS = 22;
export const THEIR_GOBLIN = 31;
export const THEIR_HEXPROOF = 32;

export const BOLT_COST = ['{R}'];

const NO_MANA = { unrestricted: 0 };

function redPool(amount: number): ManaPoolInfo {
  return {
    white: NO_MANA, blue: NO_MANA, black: NO_MANA, red: { unrestricted: amount }, green: NO_MANA, colorless: NO_MANA,
  };
}

function creature(objectId: number, name: string, controller: string): PermanentInfo {
  return {
    objectId, name, oracleId: `oracle-${objectId}`, controller, owner: controller, cardTypes: ['Creature'], subtypes: [],
    tapped: false, summoningSick: false, damageMarked: 0, counters: [], keywords: [], power: 2, toughness: 2,
  };
}

/**
 * The player holds Lightning Bolt and Detective's Phoenix with one red mana
 * in the pool. The opponent has a Goblin Guide and a hexproof Slippery
 * Bogle, which the kinds of a target cannot tell apart.
 */
export const TARGET_GAME: GetGameStateResponse = {
  ...IN_GAME,
  players: IN_GAME.players.map((player) => (
    player.playerId === ME ? { ...player, manaPool: redPool(1) } : player
  )),
  hand: [
    { objectId: BOLT, name: 'Lightning Bolt', oracleId: 'oracle-bolt', cardTypes: ['Instant'], manaCost: BOLT_COST, manaValue: 1 },
    { objectId: PHOENIX, name: "Detective's Phoenix", oracleId: 'oracle-phoenix', cardTypes: ['Creature'], manaCost: BOLT_COST, manaValue: 1 },
  ],
  battlefield: [
    creature(MY_BEARS, 'Grizzly Bears', ME),
    creature(THEIR_GOBLIN, 'Goblin Guide', OPPONENT),
    creature(THEIR_HEXPROOF, 'Slippery Bogle', OPPONENT),
  ],
  stack: [],
};

const ANY_TARGET = [TargetKind.CREATURE, TargetKind.PLAYER];

/** Lightning Bolt as the server lists it: the hexproof creature is not a legal target. */
export const CAST_BOLT: LegalAction = {
  actionType: LegalActionType.CAST_SPELL,
  objectId: BOLT,
  manaCost: BOLT_COST,
  targetRequirements: [{
    validKinds: ANY_TARGET,
    legalTargets: [playerTarget(ME), playerTarget(OPPONENT), objectTarget(MY_BEARS), objectTarget(THEIR_GOBLIN)],
  }],
};

/** Lightning Bolt as a server older than `legalTargets` lists it. */
export const CAST_BOLT_KINDS_ONLY: LegalAction = {
  ...CAST_BOLT,
  targetRequirements: [{ validKinds: ANY_TARGET }],
};

/** CR 702.103a: Detective's Phoenix has no target as a creature spell and one creature target with bestow. */
export const CAST_PHOENIX: LegalAction = {
  actionType: LegalActionType.CAST_SPELL,
  objectId: PHOENIX,
  manaCost: BOLT_COST,
  targetRequirements: [],
  bestowTarget: {
    validKinds: [TargetKind.CREATURE],
    legalTargets: [objectTarget(MY_BEARS), objectTarget(THEIR_GOBLIN)],
  },
};
