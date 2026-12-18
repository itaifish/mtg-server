import type { SpellTarget } from './actions';
import type { CastWay, LegalActionType, ManaType, TargetKind } from './enums';

export interface DecklistEntry {
  cardName: string;
  count: number;
}

/** CR 106.6: the server names each restriction on how mana can be spent. */
export const ManaRestriction = {
  CREATURE_SPELL: 'CreatureSpell',
  ELDRAZI_SPELL_OR_ABILITY: 'EldraziSpellOrAbility',
  HASTE_FOR_CREATURE_SPELL: 'HasteForCreatureSpell',
  LAND_ABILITY: 'LandAbility',
  LEGENDARY_SPELL: 'LegendarySpell',
  CREATURE_OF_CHOSEN_TYPE: 'CreatureOfChosenType',
} as const;
export type ManaRestriction = (typeof ManaRestriction)[keyof typeof ManaRestriction];

/** Mana that can pay only for what its restriction names. */
export interface RestrictedManaInfo {
  amount: number;
  /** A `ManaRestriction`. An older or newer server can send a name this client does not know. */
  restriction: string;
}

export interface ManaPoolSlotInfo {
  /** The mana that can pay for anything. */
  unrestricted: number;
  restricted?: RestrictedManaInfo[];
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
  /**
   * CR 115.1: every player and object that can be this target now. Absent
   * from a server older than the field, and the client then falls back to
   * `validKinds`.
   */
  legalTargets?: SpellTarget[];
  /** CR 115.1, 601.2c: present when an earlier target restricts this one, such as "target creature that player controls". */
  relation?: TargetRelation;
}

/** CR 115.1: what a target can be for each choice of an earlier target. */
export interface TargetRelation {
  ofTarget: number;
  choices: RelatedTargets[];
}

/** CR 115.1: the legal choices of the later target when the earlier target is `earlierTarget`. */
export interface RelatedTargets {
  earlierTarget: SpellTarget;
  legalTargets: SpellTarget[];
}

/** CR 601.2f: what a spell costs when at least one of its chosen targets is in `targets`. */
export interface TargetCost {
  targets: SpellTarget[];
  /** CR 107.4 symbols. A generic symbol reduced to nothing stays as "{0}". */
  manaCost: string[];
}

/** CR 118.9, 601.2f: a cost the card can be cast for now in place of its mana cost. */
export interface AlternativeCost {
  castWay: CastWay;
  /** CR 107.4 symbols after the cost changes that apply now. Empty when the cost has no mana. */
  manaCost: string[];
}

/** CR 118.8, 601.2b: a cost the player may pay on top of the cost the spell is cast for, such as kicker or offspring. */
export interface OptionalCost {
  /** The index to send back in the cast's `optionalCosts`. */
  index: number;
  label: string;
  /** CR 107.4 symbols of the mana this cost adds. Empty when it adds none. */
  manaCost: string[];
  /** CR 601.2f: the total cost of casting the card for its mana cost with only this optional cost, after the cost changes that apply now. */
  totalManaCost: string[];
}

export interface LegalAction {
  actionType: LegalActionType;
  objectId?: number;
  /** For ACTIVATE_MANA_ABILITY and ACTIVATE_ABILITY: the index to send back. */
  abilityIndex?: number;
  targetRequirements?: TargetRequirement[];
  /**
   * CR 601.2c: the fewest of `targetRequirements` the player must
   * choose, for "up to" and "one or two targets". Absent when every target
   * is required.
   */
  fewestTargets?: number;
  /**
   * For CAST_SPELL: CR 702.103a, the creature a spell cast with bestow
   * targets. `targetRequirements` lists the targets of the other casts.
   */
  bestowTarget?: TargetRequirement;
  /** For CAST_SPELL and ACTIVATE_ABILITY: CR 107.4 symbols. */
  manaCost?: string[];
  /** For CAST_SPELL: the alternative costs the card can be cast for now. */
  alternativeCosts?: AlternativeCost[];
  /** For CAST_SPELL: the optional additional costs of the card. Absent when it has none, and from a server older than the field. */
  optionalCosts?: OptionalCost[];
  /** For CAST_SPELL: the costs that only some legal targets give. `manaCost` is the cost with any other targets. */
  targetCosts?: TargetCost[];
  manaProduced?: ManaPoolInfo;
  /**
   * For ACTIVATE_MANA_ABILITY: CR 602.2b, 601.2h, every permanent the player
   * may sacrifice to pay the costs. Absent when no cost sacrifices a
   * permanent the player chooses, and from a server older than the field.
   */
  sacrificeCandidates?: number[];
  /** For ACTIVATE_ABILITY: the costs other than mana. */
  costs?: AbilityCostInfo[];
  /** For DECLARE_ATTACKERS: the players and planeswalkers to attack. */
  attackTargets?: AttackTargetInfo[];
  /**
   * For DECLARE_ATTACKERS: CR 508.1a, every creature the player can declare
   * as an attacker now. Absent from a server older than the field.
   */
  attackers?: number[];
  /**
   * For DECLARE_BLOCKERS: CR 509.1a, 509.1b, each attacker with every
   * creature that may block it. Absent from a server older than the field.
   */
  blockOptions?: BlockOption[];
  description?: string;
}

export interface BlockOption {
  attackerId: number;
  blockerIds: number[];
  /** CR 702.111b, 509.1b: the attacker is blocked by none or by at least this many. */
  minimumBlockers: number;
}

export type AbilityCostKind =
  | 'TAP'
  | 'SACRIFICE_SELF'
  | 'SACRIFICE'
  | 'PAY_LIFE'
  | 'EXILE_SELF'
  | 'DISCARD'
  | 'PAY_ENERGY'
  | 'REMOVE_COUNTERS'
  | 'LOYALTY'
  | 'EXERT';

export interface AbilityCostInfo {
  kind: AbilityCostKind;
  amount?: number;
  description: string;
}

export interface AttackTargetInfo {
  playerId: string;
  planeswalkerId?: number;
}

export interface SymbolPaymentEntry {
  paidWith: ManaType[];
}

export interface AttackerEntry {
  objectId: number;
  /** The defending player. */
  targetPlayerId: string;
  /** Present when attacking this planeswalker instead of the player. */
  targetPlaneswalkerId?: number;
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
  /** CR 104.3a: true when the player conceded. Absent when the player did not. */
  conceded?: boolean;
}
