import { GamePhase, GameStatus, LegalActionType, TargetKind } from '@/types/enums';
import type { GetGameStateResponse, PermanentInfo } from '@/types/api';
import type { LegalAction, ManaPoolInfo, PlayerInfo } from '@/types/models';

export const ME = 'p1';
export const OPPONENT = 'p2';
export const GAME_ID = 'g1';

export const MOUNTAIN_IN_HAND = 11;
export const BOLT = 12;
export const FOREST = 21;
export const BEARS = 22;
export const STRAND = 23;
export const GOBLIN = 31;

const NO_MANA = { unrestricted: 0 };
const GREEN_MANA: ManaPoolInfo = {
  white: NO_MANA, blue: NO_MANA, black: NO_MANA, red: NO_MANA, green: { unrestricted: 1 }, colorless: NO_MANA,
};

function player(playerId: string, name: string): PlayerInfo {
  return { playerId, name, lifeTotal: 20, ready: true, handSize: 2, librarySize: 50, poisonCounters: 1, mulliganCount: 0, hasKept: true, energy: 0 };
}

function permanent(objectId: number, name: string, controller: string, cardTypes: string[], tapped = false): PermanentInfo {
  return {
    objectId, name, oracleId: `oracle-${objectId}`, controller, owner: controller, cardTypes, subtypes: [],
    tapped, summoningSick: false, damageMarked: 0, counters: [], keywords: [], power: 2, toughness: 2,
  };
}

export const IN_GAME: GetGameStateResponse = {
  gameId: GAME_ID,
  status: GameStatus.IN_PROGRESS,
  players: [player(ME, 'Alice'), player(OPPONENT, 'Bob')],
  turnNumber: 3,
  actionCount: 7,
  phase: GamePhase.PRECOMBAT_MAIN,
  priorityPlayerId: ME,
  activePlayerId: ME,
  landsPlayedThisTurn: 0,
  hand: [
    { objectId: MOUNTAIN_IN_HAND, name: 'Mountain', oracleId: 'oracle-mountain', cardTypes: ['Land'], manaValue: 0 },
    { objectId: BOLT, name: 'Lightning Bolt', oracleId: 'oracle-bolt', cardTypes: ['Instant'], manaCost: ['{R}'], manaValue: 1 },
  ],
  battlefield: [
    permanent(FOREST, 'Forest', ME, ['Land'], true),
    permanent(BEARS, 'Grizzly Bears', ME, ['Creature']),
    permanent(STRAND, 'Flooded Strand', ME, ['Land']),
    permanent(GOBLIN, 'Goblin Guide', OPPONENT, ['Creature']),
  ],
  graveyards: [{ playerId: ME, cards: [{ objectId: 41, name: 'Shock', oracleId: 'oracle-shock', cardTypes: ['Instant'], manaValue: 1 }] }],
  stack: [{ name: 'Giant Growth', controller: OPPONENT, objectId: 51 }],
  recentEvents: [
    { sequence: 0, text: 'Turn 3, Alice: precombat main phase' },
    { sequence: 1, text: 'Bob cast Giant Growth' },
  ],
} as GetGameStateResponse;

export const MAIN_PHASE_ACTIONS: LegalAction[] = [
  { actionType: LegalActionType.PASS_PRIORITY },
  { actionType: LegalActionType.CONCEDE },
  { actionType: LegalActionType.PLAY_LAND, objectId: MOUNTAIN_IN_HAND },
  { actionType: LegalActionType.CAST_SPELL, objectId: BOLT, manaCost: ['{R}'], targetRequirements: [{ validKinds: [TargetKind.CREATURE, TargetKind.PLAYER] }] },
  { actionType: LegalActionType.ACTIVATE_ABILITY, objectId: STRAND, abilityIndex: 0, description: '{T}, Pay 1 life: SearchLibrary' },
  { actionType: LegalActionType.ACTIVATE_MANA_ABILITY, objectId: STRAND, abilityIndex: 1, manaProduced: GREEN_MANA },
];

export const ATTACK_ACTIONS: LegalAction[] = [{ actionType: LegalActionType.DECLARE_ATTACKERS }];
export const BLOCK_ACTIONS: LegalAction[] = [{ actionType: LegalActionType.DECLARE_BLOCKERS }];

export const BEING_ATTACKED: GetGameStateResponse = {
  ...IN_GAME,
  phase: GamePhase.DECLARE_BLOCKERS,
  activePlayerId: OPPONENT,
  stack: [],
  combat: { attackers: [{ objectId: GOBLIN, targetPlayerId: ME, name: 'Goblin Guide' }], blockers: [] },
};

export const MULLIGAN: GetGameStateResponse = {
  ...IN_GAME,
  status: GameStatus.MULLIGAN,
  players: [{ ...player(ME, 'Alice'), mulliganCount: 1, hasKept: false }, player(OPPONENT, 'Bob')],
  battlefield: [],
  stack: [],
  phase: undefined,
};
