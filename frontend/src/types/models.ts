import type { LegalActionType, ManaType, TargetKind } from './enums';

export interface DecklistEntry {
  cardName: string;
  count: number;
}

export interface ManaPoolSlotInfo {
  unrestricted: number;
}

export interface ManaPoolInfo {
  white: ManaPoolSlotInfo;
  blue: ManaPoolSlotInfo;
  black: ManaPoolSlotInfo;
  red: ManaPoolSlotInfo;
  green: ManaPoolSlotInfo;
  colorless: ManaPoolSlotInfo;
}

export interface PlayerInfo {
  playerId: string;
  name: string;
  lifeTotal: number;
  ready: boolean;
  handSize: number;
  librarySize: number;
  poisonCounters: number;
  energy: number;
  mulliganCount: number;
  hasKept: boolean;
  manaPool?: ManaPoolInfo;
}

export interface TargetRequirement {
  validKinds: TargetKind[];
}

export interface LegalAction {
  actionType: LegalActionType;
  objectId?: number;
  /** For ACTIVATE_MANA_ABILITY: the index to send back when activating. */
  abilityIndex?: number;
  targetRequirements?: TargetRequirement[];
  /** For CAST_SPELL: one CR 107.4 symbol per entry, for example ["{1}", "{R}"]. */
  manaCost?: string[];
  manaProduced?: ManaPoolInfo;
  description?: string;
}

export interface SymbolPaymentEntry {
  paidWith: ManaType[];
}

export interface AttackerEntry {
  objectId: number;
  targetPlayerId: string;
}

export interface BlockerEntry {
  objectId: number;
  blockingId: number;
}

export interface PlayerTarget {
  playerId: string;
}

export interface ObjectTarget {
  objectId: number;
}

export interface PlayerInfo {
  /** CR 104.3: the player lost the game or conceded. */
  hasLost?: boolean;
}
