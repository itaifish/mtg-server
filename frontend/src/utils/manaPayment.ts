import { ManaType } from '@/types/enums';
import { ManaRestriction } from '@/types/models';
import { assignMana, emptyAvailable, MANA_TYPES, planSources, sourceCostRank } from './manaSearch';
import type { Available, ManaSource, SourceOption, SymbolRequirement } from './manaSearch';
import { assignSacrifices, NO_SACRIFICE } from './sacrificeAssignment';
import type { SacrificeNeed } from './sacrificeAssignment';
import type {
  AbilityCostKind,
  LegalAction,
  ManaPoolInfo,
  ManaPoolSlotInfo,
  RestrictedManaInfo,
  OptionalCost,
  SymbolPaymentEntry,
  TargetCost,
} from '@/types/models';

/** CR 107.4: the letter of each mana type inside a mana symbol. */
const MANA_TYPE_BY_LETTER: Record<string, ManaType> = {
  W: ManaType.WHITE,
  U: ManaType.BLUE,
  B: ManaType.BLACK,
  R: ManaType.RED,
  G: ManaType.GREEN,
  C: ManaType.COLORLESS,
};

/** CR 107.4f */
const PHYREXIAN_LETTER = 'P';
/** CR 107.3 */
const X_LETTER = 'X';
/** CR 107.4f: the life that pays for one Phyrexian mana symbol. */
export const PHYREXIAN_LIFE = 2;

const POOL_SLOT_BY_MANA_TYPE = {
  [ManaType.WHITE]: 'white',
  [ManaType.BLUE]: 'blue',
  [ManaType.BLACK]: 'black',
  [ManaType.RED]: 'red',
  [ManaType.GREEN]: 'green',
  [ManaType.COLORLESS]: 'colorless',
} as const satisfies Record<ManaType, keyof ManaPoolInfo>;

const POOL_SLOTS = Object.values(POOL_SLOT_BY_MANA_TYPE);

const SYMBOL_PATTERN = /^\{(.+)\}$/;
const GENERIC_PATTERN = /^\d+$/;

/** CR 106.6: what mana is spent on, as far as a restriction on the mana cares. */
export interface SpendPurpose {
  isCreatureSpell: boolean;
  /** CR 105.2c, 205.3m: a colorless spell with the creature type Eldrazi. */
  isColorlessEldrazi: boolean;
  /** CR 205.4a: a spell with the supertype legendary. */
  isLegendarySpell: boolean;
  /** CR 106.6: an activated ability of a card with the type land, such as Field of Ruin's. Never a spell. */
  isLandAbility: boolean;
}

/** A cost that no restriction names. Only unrestricted mana pays for it. */
export const UNNAMED_PURPOSE: SpendPurpose = {
  isCreatureSpell: false,
  isColorlessEldrazi: false,
  isLegendarySpell: false,
  isLandAbility: false,
};

const RESTRICTION_ALLOWS = {
  [ManaRestriction.CREATURE_SPELL]: (purpose: SpendPurpose) => purpose.isCreatureSpell,
  [ManaRestriction.ELDRAZI_SPELL_OR_ABILITY]: (purpose: SpendPurpose) => purpose.isColorlessEldrazi,
  [ManaRestriction.HASTE_FOR_CREATURE_SPELL]: () => true,
  [ManaRestriction.LAND_ABILITY]: (purpose: SpendPurpose) => purpose.isLandAbility,
  [ManaRestriction.LEGENDARY_SPELL]: (purpose: SpendPurpose) => purpose.isLegendarySpell,
  // The server does not send the chosen creature type, so the client cannot
  // tell what this mana pays for and leaves it to the server's payment.
  [ManaRestriction.CREATURE_OF_CHOSEN_TYPE]: () => false,
} as const satisfies Record<ManaRestriction, (purpose: SpendPurpose) => boolean>;

function isKnownRestriction(restriction: string): restriction is ManaRestriction {
  return Object.hasOwn(RESTRICTION_ALLOWS, restriction);
}

/** Mana with a restriction this client does not know pays for nothing, so the server decides. */
function restrictionAllows(restriction: string, purpose: SpendPurpose): boolean {
  return isKnownRestriction(restriction) && RESTRICTION_ALLOWS[restriction](purpose);
}

function sumAmounts(entries: RestrictedManaInfo[]): number {
  return entries.reduce((sum, entry) => sum + entry.amount, 0);
}

/** CR 106.6: the mana in the slot that can pay for `purpose`. */
export function availableFor(slot: ManaPoolSlotInfo, purpose: SpendPurpose): number {
  const allowed = (slot.restricted ?? []).filter((entry) => restrictionAllows(entry.restriction, purpose));
  return slot.unrestricted + sumAmounts(allowed);
}

/** All the mana in the slot, restricted or not. */
export function slotTotal(slot: ManaPoolSlotInfo): number {
  return slot.unrestricted + sumAmounts(slot.restricted ?? []);
}

/** CR 601.2f: every mana cost a cast can end up with, depending on its targets. `manaCost` comes first. */
export function possibleCosts(manaCost: readonly string[], targetCosts: readonly TargetCost[] = []): string[][] {
  return [[...manaCost], ...targetCosts.map((cost) => cost.manaCost)];
}

/**
 * CR 601.2b, 601.2f: the cost with the chosen optional additional costs.
 * One cost chosen on top of the listed mana cost takes the server's total,
 * which has the cost changes applied. Otherwise each chosen cost adds its
 * mana after the other symbols, as the server adds it.
 */
export function costWithOptionalCosts(
  manaCost: readonly string[],
  chosen: readonly OptionalCost[],
  isListedCost: boolean,
): string[] {
  const [only, ...others] = chosen;
  if (only === undefined) return [...manaCost];
  if (isListedCost && others.length === 0) return [...only.totalManaCost];
  return [...manaCost, ...chosen.flatMap((cost) => cost.manaCost)];
}

/** The choices a caster makes before paying (CR 601.2b) that change the payment. */
export interface CastChoices {
  /** CR 107.3a: the announced X. Each {X} in the cost takes this much mana. */
  x: number;
  /** CR 107.4f: how many Phyrexian symbols, counted from the start of the cost, are paid with life. */
  phyrexianLife: number;
  purpose: SpendPurpose;
  /** CR 119.4: a player can pay only as much life as they have. Undefined skips the check. */
  lifeTotal?: number;
}

const DEFAULT_CHOICES: CastChoices = { x: 0, phyrexianLife: 0, purpose: UNNAMED_PURPOSE };

function withDefaults(choices: Partial<CastChoices> = {}): CastChoices {
  return { ...DEFAULT_CHOICES, ...choices };
}

interface ParsedSymbol {
  options: ManaType[];
  generic: number;
  isX: boolean;
  isPhyrexian: boolean;
  /** False for a symbol this client cannot pay, such as {S}. The cost is then unpayable here. */
  supported: boolean;
}

/** Parses one CR 107.4 symbol, for example "{R}", "{2}", "{W/U}", "{2/W}", "{B/P}" or "{X}". */
function parseSymbol(symbol: string): ParsedSymbol {
  const parsed: ParsedSymbol = { options: [], generic: 0, isX: false, isPhyrexian: false, supported: false };
  const inner = SYMBOL_PATTERN.exec(symbol)?.[1];
  if (!inner) return parsed;

  let supported = true;
  for (const part of inner.split('/')) {
    const manaType = MANA_TYPE_BY_LETTER[part];
    if (manaType) {
      parsed.options.push(manaType);
    } else if (GENERIC_PATTERN.test(part)) {
      parsed.generic = parseInt(part, 10);
    } else if (part === PHYREXIAN_LETTER) {
      parsed.isPhyrexian = true;
    } else if (part === X_LETTER) {
      parsed.isX = true;
    } else {
      supported = false;
    }
  }
  parsed.supported = supported && !(parsed.isPhyrexian && parsed.options.length === 0);
  return parsed;
}

interface CostRequirements {
  /** One entry per cost symbol. A symbol this client cannot pay asks for nothing here. */
  requirements: SymbolRequirement[];
  supported: boolean;
}

function requirementsFor(manaCost: string[], choices: CastChoices): CostRequirements {
  const parsed = manaCost.map(parseSymbol);
  let lifeSymbolsLeft = choices.phyrexianLife;
  const requirements = parsed.map((symbol) => {
    if (!symbol.supported) return { options: [], generic: 0 };
    if (symbol.isX) return { options: [], generic: choices.x };
    if (symbol.isPhyrexian && lifeSymbolsLeft > 0) {
      lifeSymbolsLeft--;
      return { options: [], generic: 0 };
    }
    return { options: symbol.options, generic: symbol.generic };
  });
  return { requirements, supported: parsed.every((symbol) => symbol.supported) };
}

export function xSymbolCount(manaCost: string[]): number {
  return manaCost.filter((symbol) => parseSymbol(symbol).isX).length;
}

export function phyrexianSymbolCount(manaCost: string[]): number {
  return manaCost.filter((symbol) => parseSymbol(symbol).isPhyrexian).length;
}

/** CR 107.4f: the life the chosen Phyrexian payments cost. */
export function lifeCost(manaCost: string[], choices: Partial<CastChoices> = {}): number {
  const lifeSymbols = Math.min(withDefaults(choices).phyrexianLife, phyrexianSymbolCount(manaCost));
  return lifeSymbols * PHYREXIAN_LIFE;
}

function availableFrom(pool: ManaPoolInfo, purpose: SpendPurpose): Available {
  const available = emptyAvailable();
  for (const manaType of MANA_TYPES) {
    available[manaType] = availableFor(pool[POOL_SLOT_BY_MANA_TYPE[manaType]], purpose);
  }
  return available;
}

function canPayLife(manaCost: string[], choices: CastChoices): boolean {
  return choices.lifeTotal === undefined || lifeCost(manaCost, choices) <= choices.lifeTotal;
}

/**
 * A payment for a cost the pool cannot cover. Each symbol takes what the
 * pool has left in cost order, and a colored symbol with none of its mana
 * names its first type, so the server reports what is missing.
 */
function partialPayment(requirements: SymbolRequirement[], available: Available): SymbolPaymentEntry[] {
  const left = { ...available };
  return requirements.map((requirement) => {
    if (requirement.options.length > 0) {
      const manaType = requirement.options.find((option) => left[option] > 0);
      if (manaType) {
        left[manaType]--;
        return { paidWith: [manaType] };
      }
      if (requirement.generic === 0) return { paidWith: [requirement.options[0]] };
    }
    const paidWith: ManaType[] = [];
    for (let paid = 0; paid < requirement.generic; paid++) {
      const manaType = MANA_TYPES.find((candidate) => left[candidate] > 0);
      if (!manaType) break;
      left[manaType]--;
      paidWith.push(manaType);
    }
    return { paidWith };
  });
}

/**
 * Builds the payment for a spell from the mana in the pool.
 *
 * `manaCost` holds one CR 107.4 symbol per entry, for example ["{1}", "{R}"].
 * The result has one entry per symbol. Each {X} gets `choices.x` mana, and a
 * Phyrexian symbol paid with life gets none, which is how the server tells
 * it apart. When the pool cannot pay the cost, every entry is still filled
 * in, and the server rejects the payment.
 */
export function buildManaPayment(
  manaCost: string[],
  pool: ManaPoolInfo,
  choices?: Partial<CastChoices>,
): SymbolPaymentEntry[] {
  const resolved = withDefaults(choices);
  const { requirements, supported } = requirementsFor(manaCost, resolved);
  const available = availableFrom(pool, resolved.purpose);
  const assigned = supported ? assignMana(requirements, available) : undefined;
  if (!assigned) return partialPayment(requirements, available);
  return assigned.map((paidWith) => ({ paidWith }));
}

/**
 * CR 702.51a: a creature that can be tapped for convoke, and the one mana
 * it pays by its colors.
 */
export interface ConvokeCreature {
  objectId: number;
  mana: readonly ManaType[];
}

export type ConvokeMana = readonly ConvokeCreature[];

const NO_CONVOKE: ConvokeMana = [];
const SACRIFICE_COST: AbilityCostKind = 'SACRIFICE';
const SACRIFICE_COUNT_WHEN_UNSAID = 1;

interface ConvokeTap {
  convokeObjectId: number;
}

type PaymentStep = LegalAction | ConvokeTap;

function isManaAbility(step: PaymentStep): step is LegalAction {
  return 'actionType' in step;
}

function stepCostRank(step: PaymentStep): number {
  return sourceCostRank(isManaAbility(step) ? step.costs : undefined);
}

/**
 * CR 602.2b: what a mana ability sacrifices, when the legal action lists
 * the permanents to choose from.
 */
function sacrificeNeedOf(ability: LegalAction): SacrificeNeed | undefined {
  if (!ability.sacrificeCandidates) return undefined;
  const count = (ability.costs ?? [])
    .filter((cost) => cost.kind === SACRIFICE_COST)
    .reduce((sum, cost) => sum + (cost.amount ?? SACRIFICE_COUNT_WHEN_UNSAID), 0);
  return { candidates: ability.sacrificeCandidates, count };
}

/**
 * CR 702.51a: every permanent that can help pay, once. A creature with a
 * mana ability either taps for mana or is tapped for convoke, so its mana
 * abilities and its convoke payments are the options of one source.
 */
function paymentSources(
  manaAbilities: readonly LegalAction[],
  creatures: ConvokeMana,
  purpose: SpendPurpose,
): ManaSource<PaymentStep>[] {
  const byObject = new Map<number, SourceOption<PaymentStep>[]>();
  const optionsOf = (objectId: number): SourceOption<PaymentStep>[] => {
    let options = byObject.get(objectId);
    if (!options) {
      options = [];
      byObject.set(objectId, options);
    }
    return options;
  };
  for (const ability of manaAbilities) {
    if (ability.objectId == null || !ability.manaProduced) continue;
    optionsOf(ability.objectId).push({
      ability,
      produced: availableFrom(ability.manaProduced, purpose),
      sacrifice: sacrificeNeedOf(ability),
    });
  }
  for (const creature of creatures) {
    const types = creature.mana.length > 0 ? creature.mana : [ManaType.COLORLESS];
    for (const manaType of types) {
      const produced = emptyAvailable();
      produced[manaType] = 1;
      optionsOf(creature.objectId).push({ ability: { convokeObjectId: creature.objectId }, produced });
    }
  }
  return [...byObject.values()].map((options) => ({ options }));
}

function manaCount(available: Available): number {
  return MANA_TYPES.reduce((sum, manaType) => sum + available[manaType], 0);
}

function planPayment(
  manaCost: string[],
  pool: ManaPoolInfo,
  manaAbilities: readonly LegalAction[],
  creatures: ConvokeMana,
  choices: CastChoices,
): PaymentStep[] | undefined {
  const { requirements, supported } = requirementsFor(manaCost, choices);
  if (!supported || !canPayLife(manaCost, choices)) return undefined;
  return planSources(
    requirements,
    availableFrom(pool, choices.purpose),
    paymentSources(manaAbilities, creatures, choices.purpose),
    stepCostRank,
  );
}

/**
 * CR 702.51a: whether the pool and the creatures tapped for convoke pay the
 * cost. A creature pays one mana of its color, which also pays generic mana.
 */
export function canPayWithConvokeMana(
  manaCost: string[],
  pool: ManaPoolInfo,
  creatures: ConvokeMana,
  choices?: Partial<CastChoices>,
): boolean {
  return planPayment(manaCost, pool, [], creatures, withDefaults(choices)) !== undefined;
}

/**
 * The largest X that the pool, the untapped mana sources and the convoke
 * creatures pay for.
 */
export function maxXWithConvokeMana(
  manaCost: string[],
  pool: ManaPoolInfo,
  manaAbilities: readonly LegalAction[],
  creatures: ConvokeMana,
  choices?: Partial<CastChoices>,
): number {
  const xCount = xSymbolCount(manaCost);
  if (xCount === 0) return 0;
  const resolved = withDefaults(choices);
  const mostFromSources = paymentSources(manaAbilities, creatures, resolved.purpose)
    .map((source) => Math.max(...source.options.map((option) => manaCount(option.produced))))
    .reduce((sum, most) => sum + most, 0);
  const total = manaCount(availableFrom(pool, resolved.purpose)) + mostFromSources;
  let best = 0;
  for (let x = 0; x * xCount <= total; x++) {
    if (planPayment(manaCost, pool, manaAbilities, creatures, { ...resolved, x }) !== undefined) best = x;
  }
  return best;
}

export function canPayManaCost(
  manaCost: string[],
  pool: ManaPoolInfo,
  choices?: Partial<CastChoices>,
  extraGeneric = 0,
): boolean {
  const resolved = withDefaults(choices);
  const { requirements, supported } = requirementsFor(manaCost, resolved);
  const available = availableFrom(pool, resolved.purpose);
  // CR 702.51a: a creature tapped for convoke pays one generic mana or one
  // mana of its color. The client does not know the colors of every creature,
  // so it counts them as generic only and leaves colored costs to the pool.
  available[ManaType.COLORLESS] += extraGeneric;
  return supported
    && canPayLife(manaCost, resolved)
    && assignMana(requirements, available) !== undefined;
}

/**
 * CR 107.3a: the largest X that `pool` pays for along with the rest of the
 * cost. 0 when the cost has no {X} or the pool cannot pay even X=0.
 */
export function maxX(
  manaCost: string[],
  pool: ManaPoolInfo,
  choices?: Partial<CastChoices>,
  extraGeneric = 0,
): number {
  const xCount = xSymbolCount(manaCost);
  if (xCount === 0) return 0;
  const resolved = withDefaults(choices);
  const total = MANA_TYPES.reduce(
    (sum, manaType) => sum + availableFor(pool[POOL_SLOT_BY_MANA_TYPE[manaType]], resolved.purpose),
    extraGeneric,
  );
  let best = 0;
  for (let x = 0; x * xCount <= total; x++) {
    if (canPayManaCost(manaCost, pool, { ...resolved, x }, extraGeneric)) best = x;
  }
  return best;
}

function producedFor(ability: LegalAction, manaTypes: readonly ManaType[], purpose: SpendPurpose): number {
  const produced = ability.manaProduced;
  if (!produced) return 0;
  return manaTypes.reduce(
    (sum, manaType) => sum + availableFor(produced[POOL_SLOT_BY_MANA_TYPE[manaType]], purpose),
    0,
  );
}

function addSlots(a: ManaPoolSlotInfo, b: ManaPoolSlotInfo): ManaPoolSlotInfo {
  const restricted = [...(a.restricted ?? []), ...(b.restricted ?? [])];
  return {
    unrestricted: a.unrestricted + b.unrestricted,
    ...(restricted.length > 0 ? { restricted } : {}),
  };
}

function addPools(a: ManaPoolInfo, b: ManaPoolInfo): ManaPoolInfo {
  const sum = { ...a };
  for (const slot of POOL_SLOTS) sum[slot] = addSlots(a[slot], b[slot]);
  return sum;
}

/**
 * The pool plus the mana that `manaAbilities` can still add for `purpose`.
 * A permanent with several mana abilities, such as a dual land, counts once,
 * with the ability that makes the most.
 */
export function poolWithSources(
  pool: ManaPoolInfo,
  manaAbilities: LegalAction[],
  purpose: SpendPurpose = UNNAMED_PURPOSE,
): ManaPoolInfo {
  const bestByObject = new Map<number, LegalAction>();
  for (const ability of manaAbilities) {
    if (ability.objectId == null || !ability.manaProduced) continue;
    const current = bestByObject.get(ability.objectId);
    const amount = producedFor(ability, MANA_TYPES, purpose);
    if (!current || amount > producedFor(current, MANA_TYPES, purpose)) {
      bestByObject.set(ability.objectId, ability);
    }
  }
  let total = pool;
  for (const ability of bestByObject.values()) {
    if (ability.manaProduced) total = addPools(total, ability.manaProduced);
  }
  return total;
}

export interface ManaTap {
  ability: LegalAction;
  /**
   * CR 602.2b, 601.2h: the permanent the ability sacrifices, which no
   * later ability of the plan needs.
   */
  chosenPermanent?: number;
}

/**
 * Picks the next mana ability to activate so that the pool, with the
 * creatures tapped for convoke, can pay `manaCost`.
 *
 * It searches for the fewest permanents, each tapped for one of its
 * abilities, that pay the whole cost together with the pool. A dual land
 * stays untapped when a basic land does the same job. A source whose cost
 * is only tapping comes first, and a permanent is sacrificed only when no
 * other payment exists. Returns undefined when the pool and the creatures
 * already pay the cost, or when no choice of abilities in `manaAbilities`
 * pays it.
 */
export function nextManaTap(
  manaCost: string[],
  pool: ManaPoolInfo,
  manaAbilities: readonly LegalAction[],
  choices?: Partial<CastChoices>,
  creatures: ConvokeMana = NO_CONVOKE,
): ManaTap | undefined {
  const plan = planPayment(manaCost, pool, manaAbilities, creatures, withDefaults(choices));
  const abilities = (plan ?? []).filter(isManaAbility);
  if (abilities.length === 0) return undefined;
  const sacrifices = assignSacrifices(abilities.map((ability) => sacrificeNeedOf(ability) ?? NO_SACRIFICE));
  const chosenPermanent = sacrifices?.[0][0];
  return chosenPermanent === undefined ? { ability: abilities[0] } : { ability: abilities[0], chosenPermanent };
}

export function nextManaAbilityToTap(
  manaCost: string[],
  pool: ManaPoolInfo,
  manaAbilities: readonly LegalAction[],
  choices?: Partial<CastChoices>,
): LegalAction | undefined {
  return nextManaTap(manaCost, pool, manaAbilities, choices)?.ability;
}
