import { ManaType } from '@/types/enums';
import { ManaRestriction } from '@/types/models';
import { assignMana, emptyAvailable, MANA_TYPES, planSources, sourceCostRank } from './manaSearch';
import type { Available, ManaSource, SourceOption, SymbolRequirement } from './manaSearch';
import type {
  LegalAction,
  ManaPoolInfo,
  ManaPoolSlotInfo,
  RestrictedManaInfo,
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
  /** CR 205.4d: a spell with the supertype legendary. */
  isLegendarySpell: boolean;
}

/** A cost that no restriction names. Only unrestricted mana pays for it. */
export const UNNAMED_PURPOSE: SpendPurpose = {
  isCreatureSpell: false,
  isColorlessEldrazi: false,
  isLegendarySpell: false,
};

const RESTRICTION_ALLOWS = {
  [ManaRestriction.CREATURE_SPELL]: (purpose: SpendPurpose) => purpose.isCreatureSpell,
  [ManaRestriction.ELDRAZI_SPELL_OR_ABILITY]: (purpose: SpendPurpose) => purpose.isColorlessEldrazi,
  [ManaRestriction.HASTE_FOR_CREATURE_SPELL]: () => true,
  [ManaRestriction.LEGENDARY_SPELL]: (purpose: SpendPurpose) => purpose.isLegendarySpell,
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

/** One mana each creature can pay for convoke, by its colors. */
export type ConvokeMana = readonly (readonly ManaType[])[];

function convokeSources(creatures: ConvokeMana): ManaSource<number>[] {
  return creatures.map((colors, index) => {
    const types = colors.length > 0 ? colors : [ManaType.COLORLESS];
    const options = types.map((manaType) => {
      const produced = emptyAvailable();
      produced[manaType] = 1;
      return { ability: index, produced };
    });
    return { options };
  });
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
  const resolved = withDefaults(choices);
  const { requirements, supported } = requirementsFor(manaCost, resolved);
  if (!supported || !canPayLife(manaCost, resolved)) return false;
  return planSources(
    requirements,
    availableFrom(pool, resolved.purpose),
    convokeSources(creatures),
  ) !== undefined;
}

function canPayWithSources(
  manaCost: string[],
  pool: ManaPoolInfo,
  manaAbilities: readonly LegalAction[],
  creatures: ConvokeMana,
  choices: CastChoices,
): boolean {
  const { requirements, supported } = requirementsFor(manaCost, choices);
  if (!supported || !canPayLife(manaCost, choices)) return false;
  const sources: ManaSource<LegalAction | number>[] = [
    ...sourcesFrom([...manaAbilities], choices.purpose),
    ...convokeSources(creatures),
  ];
  return planSources(
    requirements,
    availableFrom(pool, choices.purpose),
    sources,
    (ability: LegalAction | number) => (typeof ability === 'number' ? sourceCostRank(undefined) : sourceCostRank(ability.costs)),
  ) !== undefined;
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
  const landSources = new Set(manaAbilities.map((ability) => ability.objectId)).size;
  const total = MANA_TYPES.reduce(
    (sum, manaType) => sum + availableFor(pool[POOL_SLOT_BY_MANA_TYPE[manaType]], resolved.purpose),
    landSources + creatures.length,
  );
  let best = 0;
  for (let x = 0; x * xCount <= total; x++) {
    if (canPayWithSources(manaCost, pool, manaAbilities, creatures, { ...resolved, x })) best = x;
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

/** The mana abilities of each permanent, which can be tapped for one of them. */
function sourcesFrom(manaAbilities: LegalAction[], purpose: SpendPurpose): ManaSource<LegalAction>[] {
  const byObject = new Map<number, SourceOption<LegalAction>[]>();
  for (const ability of manaAbilities) {
    if (ability.objectId == null || !ability.manaProduced) continue;
    const options = byObject.get(ability.objectId) ?? [];
    options.push({ ability, produced: availableFrom(ability.manaProduced, purpose) });
    byObject.set(ability.objectId, options);
  }
  return [...byObject.values()].map((options) => ({ options }));
}

/**
 * The next land to tap so that the pool and the convoke creatures pay the
 * cost, or undefined when no land helps. The plan comes from the same search
 * that decides whether the cost is payable.
 */
export function nextManaAbilityToTapForConvoke(
  manaCost: string[],
  pool: ManaPoolInfo,
  manaAbilities: LegalAction[],
  creatures: ConvokeMana,
  choices?: Partial<CastChoices>,
): LegalAction | undefined {
  const resolved = withDefaults(choices);
  const { requirements, supported } = requirementsFor(manaCost, resolved);
  if (!supported || !canPayLife(manaCost, resolved)) return undefined;
  const sources: ManaSource<LegalAction | number>[] = [
    ...sourcesFrom(manaAbilities, resolved.purpose),
    ...convokeSources(creatures),
  ];
  const plan = planSources(
    requirements,
    availableFrom(pool, resolved.purpose),
    sources,
    (ability: LegalAction | number) => (typeof ability === 'number' ? sourceCostRank(undefined) : sourceCostRank(ability.costs)),
  );
  return plan?.find((entry): entry is LegalAction => typeof entry !== 'number');
}

/**
 * Picks the next mana ability to activate so that the pool can pay `manaCost`.
 *
 * It searches for the fewest permanents, each tapped for one of its
 * abilities, that pay the whole cost together with the pool. A dual land
 * stays untapped when a basic land does the same job. CR 605.1a: a source
 * whose cost is only tapping comes first, and a permanent is sacrificed
 * only when no other payment exists. Returns undefined when the pool
 * already pays the cost, or when no choice of abilities in `manaAbilities`
 * pays it.
 */
export function nextManaAbilityToTap(
  manaCost: string[],
  pool: ManaPoolInfo,
  manaAbilities: LegalAction[],
  choices?: Partial<CastChoices>,
): LegalAction | undefined {
  const resolved = withDefaults(choices);
  const { requirements, supported } = requirementsFor(manaCost, resolved);
  if (!supported || !canPayLife(manaCost, resolved)) return undefined;
  const plan = planSources(
    requirements,
    availableFrom(pool, resolved.purpose),
    sourcesFrom(manaAbilities, resolved.purpose),
    (ability: LegalAction) => sourceCostRank(ability.costs),
  );
  return plan?.[0];
}
