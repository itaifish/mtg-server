import { ManaType } from '@/types/enums';
import type { LegalAction, ManaPoolInfo, SymbolPaymentEntry } from '@/types/models';

/** CR 107.4: the letter of each mana type inside a mana symbol. */
const MANA_TYPE_BY_LETTER: Record<string, ManaType> = {
  W: ManaType.WHITE,
  U: ManaType.BLUE,
  B: ManaType.BLACK,
  R: ManaType.RED,
  G: ManaType.GREEN,
  C: ManaType.COLORLESS,
};

const POOL_SLOT_BY_MANA_TYPE = {
  [ManaType.WHITE]: 'white',
  [ManaType.BLUE]: 'blue',
  [ManaType.BLACK]: 'black',
  [ManaType.RED]: 'red',
  [ManaType.GREEN]: 'green',
  [ManaType.COLORLESS]: 'colorless',
} as const satisfies Record<ManaType, keyof ManaPoolInfo>;

const ALL_MANA_TYPES = Object.keys(POOL_SLOT_BY_MANA_TYPE) as ManaType[];

const SYMBOL_PATTERN = /^\{(.+)\}$/;
const GENERIC_PATTERN = /^\d+$/;

/**
 * What one mana symbol asks for.
 *
 * - `{R}`: `options` is [RED]. One red mana pays it.
 * - `{W/U}`: `options` is [WHITE, BLUE]. One mana of either type pays it.
 * - `{3}`: `generic` is 3. Three mana of any type pay it.
 * - `{2/W}`: both are set. One white mana pays it, or two mana of any type.
 * - `{X}` and symbols this client cannot pay ask for nothing.
 */
interface SymbolRequirement {
  options: ManaType[];
  generic: number;
}

type Available = Record<ManaType, number>;

/** Parses one CR 107.4 symbol, for example "{R}", "{2}", "{W/U}" or "{2/W}". */
function parseSymbol(symbol: string): SymbolRequirement {
  const requirement: SymbolRequirement = { options: [], generic: 0 };
  const inner = SYMBOL_PATTERN.exec(symbol)?.[1];
  if (!inner) return requirement;

  for (const part of inner.split('/')) {
    const manaType = MANA_TYPE_BY_LETTER[part];
    if (manaType) {
      requirement.options.push(manaType);
    } else if (GENERIC_PATTERN.test(part)) {
      requirement.generic = parseInt(part, 10);
    }
  }
  return requirement;
}

function unrestrictedMana(pool: ManaPoolInfo): Available {
  const available = {} as Available;
  for (const manaType of ALL_MANA_TYPES) {
    available[manaType] = pool[POOL_SLOT_BY_MANA_TYPE[manaType]].unrestricted;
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
function allocate(manaCost: string[], pool: ManaPoolInfo): Allocation {
  const requirements = manaCost.map(parseSymbol);
  const available = unrestrictedMana(pool);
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

function produces(ability: LegalAction, manaTypes: ManaType[]): boolean {
  const produced = ability.manaProduced;
  if (!produced) return false;
  return manaTypes.some((manaType) => produced[POOL_SLOT_BY_MANA_TYPE[manaType]].unrestricted > 0);
}

/**
 * Builds the payment for a spell from the mana in the pool.
 *
 * `manaCost` holds one CR 107.4 symbol per entry, for example ["{1}", "{R}"].
 * The result has one entry per symbol. When the pool cannot pay a symbol, its
 * entry is still filled in, and the server rejects the payment.
 */
export function buildManaPayment(manaCost: string[], pool: ManaPoolInfo): SymbolPaymentEntry[] {
  return allocate(manaCost, pool).payments;
}

export function canPayManaCost(manaCost: string[], pool: ManaPoolInfo): boolean {
  const { missingColored, missingGeneric } = allocate(manaCost, pool);
  return missingColored.length === 0 && missingGeneric === 0;
}

/**
 * Picks the next mana ability to activate so that the pool can pay `manaCost`.
 *
 * A colored symbol gets a source of its color first. A source of any color
 * pays generic mana only after every colored symbol is covered. Returns
 * undefined when the pool already pays the cost, or when no ability in
 * `manaAbilities` helps.
 */
export function nextManaAbilityToTap(
  manaCost: string[],
  pool: ManaPoolInfo,
  manaAbilities: LegalAction[],
): LegalAction | undefined {
  const { missingColored, missingGeneric } = allocate(manaCost, pool);

  if (missingColored.length > 0) {
    return manaAbilities.find((ability) => produces(ability, missingColored[0]));
  }
  if (missingGeneric > 0) {
    return manaAbilities.find((ability) => produces(ability, ALL_MANA_TYPES));
  }
  return undefined;
}
