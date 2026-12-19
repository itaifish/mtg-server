export const GameFormat = {
  STANDARD: 'STANDARD',
  MODERN: 'MODERN',
  LEGACY: 'LEGACY',
  VINTAGE: 'VINTAGE',
  COMMANDER: 'COMMANDER',
  PIONEER: 'PIONEER',
  PAUPER: 'PAUPER',
  DRAFT: 'DRAFT',
} as const;
export type GameFormat = (typeof GameFormat)[keyof typeof GameFormat];

export const GameStatus = {
  WAITING_FOR_PLAYERS: 'WAITING_FOR_PLAYERS',
  CHOOSING_PLAY_ORDER: 'CHOOSING_PLAY_ORDER',
  MULLIGAN: 'MULLIGAN',
  IN_PROGRESS: 'IN_PROGRESS',
  FINISHED: 'FINISHED',
} as const;
export type GameStatus = (typeof GameStatus)[keyof typeof GameStatus];

export const GamePhase = {
  UNTAP: 'UNTAP',
  UPKEEP: 'UPKEEP',
  DRAW: 'DRAW',
  PRECOMBAT_MAIN: 'PRECOMBAT_MAIN',
  BEGINNING_OF_COMBAT: 'BEGINNING_OF_COMBAT',
  DECLARE_ATTACKERS: 'DECLARE_ATTACKERS',
  DECLARE_BLOCKERS: 'DECLARE_BLOCKERS',
  FIRST_STRIKE_DAMAGE: 'FIRST_STRIKE_DAMAGE',
  COMBAT_DAMAGE: 'COMBAT_DAMAGE',
  END_OF_COMBAT: 'END_OF_COMBAT',
  POSTCOMBAT_MAIN: 'POSTCOMBAT_MAIN',
  END_STEP: 'END_STEP',
  CLEANUP: 'CLEANUP',
} as const;
export type GamePhase = (typeof GamePhase)[keyof typeof GamePhase];

export const ManaType = {
  WHITE: 'WHITE',
  BLUE: 'BLUE',
  BLACK: 'BLACK',
  RED: 'RED',
  GREEN: 'GREEN',
  COLORLESS: 'COLORLESS',
} as const;
export type ManaType = (typeof ManaType)[keyof typeof ManaType];

export const LegalActionType = {
  PASS_PRIORITY: 'PASS_PRIORITY',
  PLAY_LAND: 'PLAY_LAND',
  CAST_SPELL: 'CAST_SPELL',
  ACTIVATE_MANA_ABILITY: 'ACTIVATE_MANA_ABILITY',
  ACTIVATE_ABILITY: 'ACTIVATE_ABILITY',
  DECLARE_ATTACKERS: 'DECLARE_ATTACKERS',
  DECLARE_BLOCKERS: 'DECLARE_BLOCKERS',
  CHOOSE_FIRST_PLAYER: 'CHOOSE_FIRST_PLAYER',
  KEEP_HAND: 'KEEP_HAND',
  MULLIGAN: 'MULLIGAN',
  REVEAL_OPENING_HAND: 'REVEAL_OPENING_HAND',
  CONCEDE: 'CONCEDE',
  MAKE_CHOICE: 'MAKE_CHOICE',
} as const;
export type LegalActionType =
  (typeof LegalActionType)[keyof typeof LegalActionType];

export const TargetKind = {
  PLAYER: 'PLAYER',
  CREATURE: 'CREATURE',
  PLANESWALKER: 'PLANESWALKER',
  ARTIFACT: 'ARTIFACT',
  ENCHANTMENT: 'ENCHANTMENT',
  LAND: 'LAND',
  PERMANENT: 'PERMANENT',
  BATTLE: 'BATTLE',
  SPELL: 'SPELL',
} as const;
export type TargetKind = (typeof TargetKind)[keyof typeof TargetKind];

/** CR 601.2b, 118.9: the cost a card is cast for. The client sends the ways it asks the player about. */
export const CastWay = {
  NORMAL: 'NORMAL',
  DASH: 'DASH',
  ESCAPE: 'ESCAPE',
  EVOKE: 'EVOKE',
  WARP: 'WARP',
  SACRIFICE: 'SACRIFICE',
  BESTOW: 'BESTOW',
  FLASHBACK: 'FLASHBACK',
  IMPENDING: 'IMPENDING',
  PITCH: 'PITCH',
  SPECTACLE: 'SPECTACLE',
} as const;
export type CastWay = (typeof CastWay)[keyof typeof CastWay];

export const AutoPassMode = {
  NONE: 'NONE',
  UNTIL_PHASE: 'UNTIL_PHASE',
  UNTIL_STACK_OR_TURN: 'UNTIL_STACK_OR_TURN',
  UNTIL_STACK_EMPTY: 'UNTIL_STACK_EMPTY',
  UNTIL_END_OF_TURN: 'UNTIL_END_OF_TURN',
  UNTIL_MY_NEXT_TURN: 'UNTIL_MY_NEXT_TURN',
} as const;
export type AutoPassMode = (typeof AutoPassMode)[keyof typeof AutoPassMode];

/** The optional time each player gets for the whole game. No value means no clock. */
export const TimeBank = {
  TEN_MINUTES: 'TEN_MINUTES',
  TWENTY_FIVE_MINUTES: 'TWENTY_FIVE_MINUTES',
  FIFTY_MINUTES: 'FIFTY_MINUTES',
} as const;
export type TimeBank = (typeof TimeBank)[keyof typeof TimeBank];

export const MatchLength = {
  BEST_OF_ONE: 'BEST_OF_ONE',
  BEST_OF_THREE: 'BEST_OF_THREE',
} as const;
export type MatchLength = (typeof MatchLength)[keyof typeof MatchLength];

export const MatchStatus = {
  IN_GAME: 'IN_GAME',
  SIDEBOARDING: 'SIDEBOARDING',
  FINISHED: 'FINISHED',
} as const;
export type MatchStatus = (typeof MatchStatus)[keyof typeof MatchStatus];

/** CR 103.1: the chooser takes the first turn or lets the opponent take it. */
export const PlayOrDraw = {
  PLAY: 'PLAY',
  DRAW: 'DRAW',
} as const;
export type PlayOrDraw = (typeof PlayOrDraw)[keyof typeof PlayOrDraw];
