import { objectTarget, playerTarget } from '@/types/actions';
import { LegalActionType, TargetKind } from '@/types/enums';
import type { GetGameStateResponse, PermanentInfo } from '@/types/api';
import type { LegalAction, ManaPoolInfo, TargetRelation } from '@/types/models';
import { IN_GAME, ME, OPPONENT } from './gameA11yFixtures';

export const THIRD_PLAYER = 'p3';
export const THIRD_PLAYER_NAME = 'Carol';

export const BLAZE = 14;
export const MY_BEARS = 22;
export const BOB_GOBLIN = 31;
export const CAROL_SWIFTSPEAR = 61;
export const CAROL_CHANDRA = 62;
export const CHANDRA_NAME = 'Chandra, Torch of Defiance';

const BLAZE_COST = ['{R}', '{R}'];
const NO_MANA = { unrestricted: 0 };
const TWO_RED: ManaPoolInfo = {
  white: NO_MANA, blue: NO_MANA, black: NO_MANA, red: { unrestricted: 2 }, green: NO_MANA, colorless: NO_MANA,
};

function permanent(objectId: number, name: string, controller: string, cardType: string): PermanentInfo {
  return {
    objectId, name, oracleId: `oracle-${objectId}`, controller, owner: controller, cardTypes: [cardType], subtypes: [],
    tapped: false, summoningSick: false, damageMarked: 0, counters: [], keywords: [], power: 2, toughness: 2,
  };
}

export const THREE_PLAYER_GAME: GetGameStateResponse = {
  ...IN_GAME,
  players: [
    ...IN_GAME.players.map((player) => (player.playerId === ME ? { ...player, manaPool: TWO_RED } : player)),
    { ...IN_GAME.players[0], playerId: THIRD_PLAYER, name: THIRD_PLAYER_NAME },
  ],
  hand: [
    { objectId: BLAZE, name: 'Searing Blaze', oracleId: 'oracle-blaze', cardTypes: ['Instant'], manaCost: BLAZE_COST, manaValue: 2 },
  ],
  battlefield: [
    permanent(MY_BEARS, 'Grizzly Bears', ME, 'Creature'),
    permanent(BOB_GOBLIN, 'Goblin Guide', OPPONENT, 'Creature'),
    permanent(CAROL_SWIFTSPEAR, 'Monastery Swiftspear', THIRD_PLAYER, 'Creature'),
    permanent(CAROL_CHANDRA, CHANDRA_NAME, THIRD_PLAYER, 'Planeswalker'),
  ],
  stack: [],
};

/** CR 115.1: "target creature that player controls" for each player or planeswalker Searing Blaze can take. */
export const BLAZE_RELATION: TargetRelation = {
  ofTarget: 0,
  choices: [
    { earlierTarget: playerTarget(ME), legalTargets: [objectTarget(MY_BEARS)] },
    { earlierTarget: playerTarget(OPPONENT), legalTargets: [objectTarget(BOB_GOBLIN)] },
    { earlierTarget: playerTarget(THIRD_PLAYER), legalTargets: [objectTarget(CAROL_SWIFTSPEAR)] },
    { earlierTarget: objectTarget(CAROL_CHANDRA), legalTargets: [objectTarget(CAROL_SWIFTSPEAR)] },
  ],
};

export const CAST_BLAZE: LegalAction = {
  actionType: LegalActionType.CAST_SPELL,
  objectId: BLAZE,
  manaCost: BLAZE_COST,
  targetRequirements: [
    {
      validKinds: [TargetKind.PLAYER, TargetKind.PLANESWALKER],
      legalTargets: [playerTarget(ME), playerTarget(OPPONENT), playerTarget(THIRD_PLAYER), objectTarget(CAROL_CHANDRA)],
    },
    {
      validKinds: [TargetKind.CREATURE],
      legalTargets: [objectTarget(MY_BEARS), objectTarget(BOB_GOBLIN), objectTarget(CAROL_SWIFTSPEAR)],
      relation: BLAZE_RELATION,
    },
  ],
};
