import type {
  AttackerEntry,
  BlockerEntry,
  ObjectTarget,
  PlayerTarget,
  SymbolPaymentEntry,
} from './models';
import type { AutoPassMode, CastWay, GamePhase } from './enums';

/** An action with no fields. The server expects an empty object. */
export type EmptyAction = Record<string, never>;

export type PassPriorityAction = EmptyAction;

export interface PlayLandAction {
  objectId: number;
}

export interface CastSpellAction {
  objectId: number;
  manaPayment: SymbolPaymentEntry[];
  targets?: SpellTarget[];
  modeChoices?: number[];
  /** CR 107.3a: the announced X. Sent for every cost with {X}, so X=0 is not asked again. */
  x?: number;
  /** The cost the player chose. Without it, the server asks which cost to pay when there is more than one. */
  castWay?: CastWay;
  /**
   * CR 601.2b: the indexes of the optional additional costs paid, which the
   * payment covers. Without it, the server asks which ones to pay.
   */
  optionalCosts?: number[];
}

export interface ActivateManaAbilityAction {
  objectId: number;
  abilityIndex: number;
  /**
   * CR 602.2b, 601.2h: the permanent to sacrifice, one of the
   * `sacrificeCandidates` of the legal action.
   */
  chosenPermanent?: number;
  /** CR 605.3a: the object whose spell or ability the mana pays for. The server never sacrifices it. */
  payingFor?: number;
}

export interface ActivateAbilityAction {
  objectId: number;
  abilityIndex: number;
  targets?: SpellTarget[];
  manaPayment?: SymbolPaymentEntry[];
}

export interface DeclareAttackersAction {
  attackers: AttackerEntry[];
}

export interface DeclareBlockersAction {
  blockers: BlockerEntry[];
}

export interface ChooseFirstPlayerAction {
  firstPlayerId: string;
}

export interface KeepHandAction {
  cardsToBottom?: number[];
}

export type MulliganAction = EmptyAction;

export interface RevealOpeningHandAction {
  objectId: number;
}

export type ConcedeAction = EmptyAction;

export interface SetAutoPassAction {
  mode: AutoPassMode;
  stopAtPhase?: GamePhase;
}

export type SpellTarget =
  | { player: PlayerTarget }
  | { object: ObjectTarget };

/** Exactly one key is present. */
export type ActionInput =
  | { passPriority: PassPriorityAction }
  | { playLand: PlayLandAction }
  | { castSpell: CastSpellAction }
  | { activateManaAbility: ActivateManaAbilityAction }
  | { activateAbility: ActivateAbilityAction }
  | { declareAttackers: DeclareAttackersAction }
  | { declareBlockers: DeclareBlockersAction }
  | { chooseFirstPlayer: ChooseFirstPlayerAction }
  | { keepHand: KeepHandAction }
  | { mulligan: MulliganAction }
  | { revealOpeningHand: RevealOpeningHandAction }
  | { concede: ConcedeAction }
  | { setAutoPass: SetAutoPassAction }
  | { makeChoice: MakeChoiceAction };

/** Exactly one member is set, matching the pending decision's kind. */
export type MakeChoiceAction =
  | { yesNo: YesNoAnswer }
  | { chooseObjects: ChooseObjectsAnswer }
  | { chooseNumber: ChooseNumberAnswer }
  | { chooseMode: ChooseModeAnswer }
  | { orderObjects: OrderObjectsAnswer };

export interface YesNoAnswer {
  value: boolean;
}

export interface ChooseObjectsAnswer {
  targets: SpellTarget[];
}

export interface ChooseNumberAnswer {
  value: number;
}

export interface ChooseModeAnswer {
  indices: number[];
}

export interface OrderObjectsAnswer {
  objectIds: number[];
}

export function createPassPriority(): ActionInput {
  return { passPriority: {} };
}

export function createPlayLand(objectId: number): ActionInput {
  return { playLand: { objectId } };
}

export function createCastSpell(
  objectId: number,
  manaPayment: SymbolPaymentEntry[],
  targets?: SpellTarget[],
  modeChoices?: number[],
  x?: number,
  castWay?: CastWay,
  optionalCosts?: number[],
): ActionInput {
  return { castSpell: { objectId, manaPayment, targets, modeChoices, x, castWay, optionalCosts } };
}

export function createActivateManaAbility(
  objectId: number,
  abilityIndex: number,
  sacrifice: Pick<ActivateManaAbilityAction, 'chosenPermanent' | 'payingFor'> = {},
): ActionInput {
  return { activateManaAbility: { objectId, abilityIndex, ...sacrifice } };
}

export function createActivateAbility(
  objectId: number,
  abilityIndex: number,
  targets?: SpellTarget[],
  manaPayment?: SymbolPaymentEntry[],
): ActionInput {
  return { activateAbility: { objectId, abilityIndex, targets, manaPayment } };
}

export function createDeclareAttackers(
  attackers: AttackerEntry[],
): ActionInput {
  return { declareAttackers: { attackers } };
}

export function createDeclareBlockers(blockers: BlockerEntry[]): ActionInput {
  return { declareBlockers: { blockers } };
}

export function createChooseFirstPlayer(firstPlayerId: string): ActionInput {
  return { chooseFirstPlayer: { firstPlayerId } };
}

export function createKeepHand(cardsToBottom?: number[]): ActionInput {
  return { keepHand: { cardsToBottom } };
}

export function createMulligan(): ActionInput {
  return { mulligan: {} };
}

export function createRevealOpeningHand(objectId: number): ActionInput {
  return { revealOpeningHand: { objectId } };
}

export function createConcede(): ActionInput {
  return { concede: {} };
}

export function createMakeChoice(yesNo: boolean): ActionInput {
  return { makeChoice: { yesNo: { value: yesNo } } };
}

export function createChooseObjects(targets: SpellTarget[]): ActionInput {
  return { makeChoice: { chooseObjects: { targets } } };
}

export function createChooseNumber(value: number): ActionInput {
  return { makeChoice: { chooseNumber: { value } } };
}

export function createChooseMode(indices: number[]): ActionInput {
  return { makeChoice: { chooseMode: { indices } } };
}

export function createOrderObjects(objectIds: number[]): ActionInput {
  return { makeChoice: { orderObjects: { objectIds } } };
}

export function createSetAutoPass(mode: AutoPassMode, stopAtPhase?: GamePhase): ActionInput {
  return { setAutoPass: { mode, stopAtPhase } };
}

export function isPlayerTarget(
  target: SpellTarget,
): target is { player: PlayerTarget } {
  return 'player' in target;
}

export function isObjectTarget(
  target: SpellTarget,
): target is { object: ObjectTarget } {
  return 'object' in target;
}

export function playerTarget(playerId: string): SpellTarget {
  return { player: { playerId } };
}

export function objectTarget(objectId: number): SpellTarget {
  return { object: { objectId } };
}
