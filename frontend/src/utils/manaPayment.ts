import { ManaType } from '@/types/enums';
import { ManaRestriction } from '@/types/models';
import type {
  LegalAction,
  ManaPoolInfo,
  ManaPoolSlotInfo,
  RestrictedManaInfo,
  SymbolPaymentEntry,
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

const ALL_MANA_TYPES = Object.keys(POOL_SLOT_BY_MANA_TYPE) as ManaType[];
const POOL_SLOTS = Object.values(POOL_SLOT_BY_MANA_TYPE);

const SYMBOL_PATTERN = /^\{(.+)\}$/;
const GENERIC_PATTERN = /^\d+$/;

/** CR 106.6: what mana is spent on, as far as a restriction on the mana cares. */
export interface SpendPurpose {
  isCreatureSpell: boolean;
  /** CR 105.2c, 205.3m: a colorless spell with the creature type Eldrazi. */
  isColorlessEldrazi: boolean;
}

/** A cost that no restriction names. Only unrestricted mana pays for it. */
export const UNNAMED_PURPOSE: SpendPurpose = { isCreatureSpell: false, isColorlessEldrazi: false };

const RESTRICTION_ALLOWS = {
  [ManaRestriction.CREATURE_SPELL]: (purpose: SpendPurpose) => purpose.isCreatureSpell,
  [ManaRestriction.ELDRAZI_SPELL_OR_ABILITY]: (purpose: SpendPurpose) => purpose.isColorlessEldrazi,
  [ManaRestriction.HASTE_FOR_CREATURE_SPELL]: () => true,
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

/**
 * What one mana symbol asks for.
 *
 * - `{R}`: `options` is [RED]. One red mana pays it.
 * - `{W/U}`: `options` is [WHITE, BLUE]. One mana of either type pays it.
 * - `{3}`: `generic` is 3. Three mana of any type pay it.
 * - `{2/W}`: both are set. One white mana pays it, or two mana of any type.
 * - `{X}`: `generic` is the announced X.
 * - `{B/P}` paid with life, and symbols this client cannot pay, ask for no mana.
 */
interface SymbolRequirement {
  options: ManaType[];
  generic: number;
}

interface ParsedSymbol {
  options: ManaType[];
  generic: number;
  isX: boolean;
  isPhyrexian: boolean;
}

type Available = Record<ManaType, number>;

/** Parses one CR 107.4 symbol, for example "{R}", "{2}", "{W/U}", "{2/W}", "{B/P}" or "{X}". */
function parseSymbol(symbol: string): ParsedSymbol {
  const parsed: ParsedSymbol = { options: [], generic: 0, isX: false, isPhyrexian: false };
  const inner = SYMBOL_PATTERN.exec(symbol)?.[1];
  if (!inner) return parsed;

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
    }
  }
  return parsed;
}

function requirementsFor(manaCost: string[], choices: CastChoices): SymbolRequirement[] {
  let lifeSymbolsLeft = choices.phyrexianLife;
  return manaCost.map(parseSymbol).map((parsed) => {
    if (parsed.isX) return { options: [], generic: choices.x };
    if (parsed.isPhyrexian && lifeSymbolsLeft > 0) {
      lifeSymbolsLeft--;
      return { options: [], generic: 0 };
    }
    return { options: parsed.options, generic: parsed.generic };
  });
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

function availableMana(pool: ManaPoolInfo, purpose: SpendPurpose): Available {
  const available = {} as Available;
  for (const manaType of ALL_MANA_TYPES) {
    available[manaType] = availableFor(pool[POOL_SLOT_BY_MANA_TYPE[manaType]], purpose);
  }
  return available;
}

interface Allocation {
  /** One entry per cost symbol, in the order of the cost. */
  payments: SymbolPaymentEntry[];
  /** Colored symbols the pool cannot pay. Each lists the types that would pay it. */
  missingColored: ManaType[][];
  /** Mana of any type that the pool still lacks. */
  missingGeneric: number;
}

/**
 * Assigns the mana in the pool to the symbols of a cost. Colored symbols take
 * their mana first, so that a generic symbol never uses up the only mana
 * that could pay a colored one.
 */
function allocate(manaCost: string[], pool: ManaPoolInfo, choices: CastChoices): Allocation {
  const requirements = requirementsFor(manaCost, choices);
  const available = availableMana(pool, choices.purpose);
  const payments: (SymbolPaymentEntry | undefined)[] = requirements.map(() => undefined);
  const missingColored: ManaType[][] = [];

  // A symbol with one option goes before a hybrid symbol, which has a choice.
  const coloredFirst = requirements
    .map((requirement, index) => ({ requirement, index }))
    .filter(({ requirement }) => requirement.options.length > 0)
    .sort((a, b) => a.requirement.options.length - b.requirement.options.length);

  for (const { requirement, index } of coloredFirst) {
    const manaType = requirement.options.find((option) => available[option] > 0);
    if (manaType) {
      available[manaType]--;
      payments[index] = { paidWith: [manaType] };
    } else if (requirement.generic === 0) {
      missingColored.push(requirement.options);
      payments[index] = { paidWith: [requirement.options[0]] };
    }
  }

  let missingGeneric = 0;
  requirements.forEach((requirement, index) => {
    if (payments[index]) return;
    const paidWith: ManaType[] = [];
    for (let paid = 0; paid < requirement.generic; paid++) {
      const manaType = ALL_MANA_TYPES.find((candidate) => available[candidate] > 0);
      if (manaType) {
        available[manaType]--;
        paidWith.push(manaType);
      } else {
        missingGeneric++;
      }
    }
    payments[index] = { paidWith };
  });

  return {
    payments: payments.map((payment) => payment ?? { paidWith: [] }),
    missingColored,
    missingGeneric,
  };
}

function producedFor(ability: LegalAction, manaTypes: ManaType[], purpose: SpendPurpose): number {
  const produced = ability.manaProduced;
  if (!produced) return 0;
  return manaTypes.reduce(
    (sum, manaType) => sum + availableFor(produced[POOL_SLOT_BY_MANA_TYPE[manaType]], purpose),
    0,
  );
}

/** The ability in `abilities` that makes the most mana of `manaTypes` for `purpose`. */
function bestSource(
  abilities: LegalAction[],
  manaTypes: ManaType[],
  purpose: SpendPurpose,
): LegalAction | undefined {
  let best: LegalAction | undefined;
  let bestAmount = 0;
  for (const ability of abilities) {
    const amount = producedFor(ability, manaTypes, purpose);
    if (amount > bestAmount) {
      best = ability;
      bestAmount = amount;
    }
  }
  return best;
}

/**
 * Builds the payment for a spell from the mana in the pool.
 *
 * `manaCost` holds one CR 107.4 symbol per entry, for example ["{1}", "{R}"].
 * The result has one entry per symbol. Each {X} gets `choices.x` mana, and a
 * Phyrexian symbol paid with life gets none, which is how the server tells
 * it apart. When the pool cannot pay a symbol, its entry is still filled
 * in, and the server rejects the payment.
 */
export function buildManaPayment(
  manaCost: string[],
  pool: ManaPoolInfo,
  choices?: Partial<CastChoices>,
): SymbolPaymentEntry[] {
  return allocate(manaCost, pool, withDefaults(choices)).payments;
}

export function canPayManaCost(
  manaCost: string[],
  pool: ManaPoolInfo,
  choices?: Partial<CastChoices>,
): boolean {
  const resolved = withDefaults(choices);
  if (resolved.lifeTotal !== undefined && lifeCost(manaCost, resolved) > resolved.lifeTotal) {
    return false;
  }
  const { missingColored, missingGeneric } = allocate(manaCost, pool, resolved);
  return missingColored.length === 0 && missingGeneric === 0;
}

/**
 * CR 107.3a: the largest X that `pool` pays for along with the rest of the
 * cost. 0 when the cost has no {X} or the pool cannot pay even X=0.
 */
export function maxX(manaCost: string[], pool: ManaPoolInfo, choices?: Partial<CastChoices>): number {
  const xCount = xSymbolCount(manaCost);
  if (xCount === 0) return 0;
  const resolved = withDefaults(choices);
  const total = ALL_MANA_TYPES.reduce(
    (sum, manaType) => sum + availableFor(pool[POOL_SLOT_BY_MANA_TYPE[manaType]], resolved.purpose),
    0,
  );
  let best = 0;
  for (let x = 0; x * xCount <= total; x++) {
    if (canPayManaCost(manaCost, pool, { ...resolved, x })) best = x;
  }
  return best;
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
    const amount = producedFor(ability, ALL_MANA_TYPES, purpose);
    if (!current || amount > producedFor(current, ALL_MANA_TYPES, purpose)) {
      bestByObject.set(ability.objectId, ability);
    }
  }
  let total = pool;
  for (const ability of bestByObject.values()) {
    if (ability.manaProduced) total = addPools(total, ability.manaProduced);
  }
  return total;
}

/**
 * Picks the next mana ability to activate so that the pool can pay `manaCost`.
 *
 * A colored symbol gets a source of its color first. A source of any color
 * pays generic mana only after every colored symbol is covered. Among the
 * sources that help, the one that makes the most mana for the purpose goes
 * first. Returns undefined when the pool already pays the cost, or when no
 * ability in `manaAbilities` helps.
 */
export function nextManaAbilityToTap(
  manaCost: string[],
  pool: ManaPoolInfo,
  manaAbilities: LegalAction[],
  choices?: Partial<CastChoices>,
): LegalAction | undefined {
  const resolved = withDefaults(choices);
  const { missingColored, missingGeneric } = allocate(manaCost, pool, resolved);

  if (missingColored.length > 0) {
    return bestSource(manaAbilities, missingColored[0], resolved.purpose);
  }
  if (missingGeneric > 0) {
    return bestSource(manaAbilities, ALL_MANA_TYPES, resolved.purpose);
  }
  return undefined;
}
