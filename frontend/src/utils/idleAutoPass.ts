import { GamePhase, LegalActionType } from '@/types/enums';
import type { LegalAction } from '@/types/models';
import type { PermanentInfo, StackEntryInfo } from '@/types/api';
import type { AffordabilityCheck } from './affordability';
import { canBlockAny } from './blockOptions';
import { possibleCosts } from './manaPayment';

/**
 * Actions that never change what happens next when they are all a player can
 * do. Mana abilities count, because mana with nothing to spend it on empties
 * at the end of the step (CR 500.4).
 */
const ACTIONS_THAT_CHANGE_NOTHING: ReadonlySet<LegalActionType> = new Set([
  LegalActionType.PASS_PRIORITY,
  LegalActionType.ACTIVATE_MANA_ABILITY,
  LegalActionType.CONCEDE,
]);

/** Plays that cost mana, and so are out of reach when the player cannot pay. */
const PAID_PLAYS: ReadonlySet<LegalActionType> = new Set([
  LegalActionType.CAST_SPELL,
  LegalActionType.ACTIVATE_ABILITY,
]);

/** Plays the player must always decide on, whatever turn it is. */
const ALWAYS_STOP_FOR: ReadonlySet<LegalActionType> = new Set([
  LegalActionType.DECLARE_ATTACKERS,
  LegalActionType.DECLARE_BLOCKERS,
  LegalActionType.MAKE_CHOICE,
  // CR 103.6: the untap step of the first turn is the only chance to use it.
  LegalActionType.REVEAL_OPENING_HAND,
]);

/**
 * CR 117.3c: the player who cast a spell or activated an ability gets
 * priority again. With "Hold Priority" on, the player keeps it while the top
 * of the stack is theirs, so they can respond to it.
 */
export function holdsPriority(
  holdPriority: boolean,
  stack: readonly Pick<StackEntryInfo, 'controller'>[],
  playerId: string,
): boolean {
  return holdPriority && stack.at(-1)?.controller === playerId;
}

const canPass = (actions: readonly LegalAction[]) =>
  actions.some((action) => action.actionType === LegalActionType.PASS_PRIORITY);

/**
 * True when the player may pass and has nothing else they can do. With
 * `isAffordable`, a spell or ability whose mana cost the player cannot pay
 * does not count as something to do.
 */
export function canOnlyPass(
  actions: readonly LegalAction[],
  isAffordable?: AffordabilityCheck,
): boolean {
  return canPass(actions) && actions.every((action) =>
    ACTIONS_THAT_CHANGE_NOTHING.has(action.actionType)
    || (isAffordable !== undefined && PAID_PLAYS.has(action.actionType) && action.manaCost !== undefined
      && !payableCosts(action).some((cost) => isAffordable(cost, action))));
}

/** CR 118.9: a spell may be cast for an alternative cost the server lists, such as warp or a pitch cost. */
function payableCosts(action: LegalAction): string[][] {
  const alternatives = (action.alternativeCosts ?? []).map((alternative) => alternative.manaCost);
  return [...possibleCosts(action.manaCost ?? [], action.targetCosts), ...alternatives];
}

const CREATURE_TYPE = 'Creature';
const HASTE = 'haste';

type CombatPermanent = Pick<PermanentInfo, 'controller' | 'cardTypes' | 'tapped' | 'summoningSick'> & { keywords?: string[] };

/** CR 302.6, 702.10: a creature that came under its controller's control this turn attacks only with haste. */
export function canAttackNow(permanent: Pick<CombatPermanent, 'summoningSick' | 'keywords'>): boolean {
  return !permanent.summoningSick || (permanent.keywords ?? []).some((keyword) => keyword.toLowerCase() === HASTE);
}

function untappedCreatures(battlefield: readonly CombatPermanent[], playerId: string): CombatPermanent[] {
  return battlefield.filter((permanent) => permanent.controller === playerId
    && !permanent.tapped
    && (permanent.cardTypes ?? []).includes(CREATURE_TYPE));
}

export type EmptyCombatDeclaration = 'attackers' | 'blockers';

/**
 * Which declaration the player is asked for but has no creature to make, so
 * the only possible answer is "none". Null when there is a real choice.
 */
export function emptyCombatDeclaration(
  actions: readonly LegalAction[],
  battlefield: readonly CombatPermanent[],
  playerId: string,
): EmptyCombatDeclaration | null {
  const asked = (type: LegalActionType) => actions.find((action) => action.actionType === type);
  const creatures = untappedCreatures(battlefield, playerId);
  const block = asked(LegalActionType.DECLARE_BLOCKERS);
  if (block !== undefined) {
    // CR 509.1a: the server's list is the legal blocks. An older server sends none.
    const canBlock = block.blockOptions !== undefined ? canBlockAny(block.blockOptions) : creatures.length > 0;
    if (!canBlock) return 'blockers';
  }
  const attack = asked(LegalActionType.DECLARE_ATTACKERS);
  if (attack === undefined) return null;
  // CR 508.1a: the server's list is the creatures that can attack. An older server sends none.
  const canDeclare = attack.attackers !== undefined ? attack.attackers.length > 0 : creatures.some(canAttackNow);
  return canDeclare ? null : 'attackers';
}

export interface SkipStepInput {
  actions: readonly LegalAction[];
  isMyTurn: boolean;
  stackIsEmpty: boolean;
  phase: GamePhase | undefined;
  /** The steps the player marked as stops in the phase bar. */
  phaseStops: readonly GamePhase[];
  isAffordable: AffordabilityCheck;
  /** True after the player declared attackers this turn, when combat tricks matter. */
  creaturesAttacking: boolean;
}

/** On the player's turn with an empty stack, the steps worth stopping in. */
const MY_TURN_STOPS: ReadonlySet<GamePhase> = new Set([
  GamePhase.PRECOMBAT_MAIN,
  GamePhase.POSTCOMBAT_MAIN,
]);

/**
 * Whether "Skip idle steps" passes for the player now:
 *
 * - never when they must declare attackers or blockers or answer a choice,
 *   or in a step they marked as a stop;
 * - with nothing on the stack, on the opponent's turn, so instants in hand
 *   do not stop every step;
 * - with nothing on the stack, on the player's turn, outside the main phases
 *   and outside the declare blockers step of an attack;
 * - otherwise only when they cannot do anything but pass.
 */
export function shouldSkipStep(input: SkipStepInput): boolean {
  const { actions, isMyTurn, stackIsEmpty, phase, phaseStops, isAffordable } = input;
  if (!canPass(actions)) return false;
  if (actions.some((action) => ALWAYS_STOP_FOR.has(action.actionType))) return false;
  if (phase !== undefined && phaseStops.includes(phase)) return false;
  if (stackIsEmpty) {
    if (!isMyTurn) return true;
    const stopsHere = phase !== undefined
      && (MY_TURN_STOPS.has(phase) || (phase === GamePhase.DECLARE_BLOCKERS && input.creaturesAttacking));
    if (!stopsHere) return true;
  }
  return canOnlyPass(actions, isAffordable);
}
