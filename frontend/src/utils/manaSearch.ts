import { ManaType } from '@/types/enums';
import type { AbilityCostInfo, AbilityCostKind } from '@/types/models';
import { assignSacrifices, sacrificeKey } from './sacrificeAssignment';
import type { SacrificeNeed } from './sacrificeAssignment';

/** Every mana type, in the order generic costs take them. */
export const MANA_TYPES = Object.values(ManaType);

/** How much mana of each type can be spent. */
export type Available = Record<ManaType, number>;

/**
 * What one mana symbol asks for.
 *
 * - `{R}`: `options` is [RED]. One red mana pays it.
 * - `{W/U}`: `options` is [WHITE, BLUE]. One mana of either type pays it.
 * - `{3}`: `generic` is 3. Three mana of any type pay it.
 * - `{2/W}`: both are set. One white mana pays it, or two mana of any type.
 * - `{X}`: `generic` is the announced X.
 * - `{B/P}` paid with life asks for no mana.
 */
export interface SymbolRequirement {
  options: ManaType[];
  generic: number;
}

/** One mana ability of a permanent, and the mana it adds for the spend purpose. */
export interface SourceOption<T> {
  ability: T;
  produced: Available;
  /** CR 602.2b: the permanents the ability sacrifices from, when the player chooses them. */
  sacrifice?: SacrificeNeed;
}

/** How much a mana ability gives up besides what it adds. */
export type SourceCost = 'TAP_ONLY' | 'OTHER' | 'PERMANENT';

const SOURCE_COST_RANK: Record<SourceCost, number> = { TAP_ONLY: 0, OTHER: 1, PERMANENT: 2 };
const TAP_ABILITY_COSTS: ReadonlySet<AbilityCostKind> = new Set(['TAP']);
const PERMANENT_LOSS_COSTS: ReadonlySet<AbilityCostKind> = new Set(['SACRIFICE', 'SACRIFICE_SELF', 'EXILE_SELF']);

export function sourceCostRank(costs: readonly AbilityCostInfo[] | undefined): number {
  if (!costs || costs.every((cost) => TAP_ABILITY_COSTS.has(cost.kind))) return SOURCE_COST_RANK.TAP_ONLY;
  if (costs.some((cost) => PERMANENT_LOSS_COSTS.has(cost.kind))) return SOURCE_COST_RANK.PERMANENT;
  return SOURCE_COST_RANK.OTHER;
}

/** A permanent that can be tapped for mana with one of its abilities. */
export interface ManaSource<T> {
  options: SourceOption<T>[];
}

export function emptyAvailable(): Available {
  return Object.fromEntries(MANA_TYPES.map((manaType) => [manaType, 0])) as Available;
}

function total(available: Available): number {
  return MANA_TYPES.reduce((sum, manaType) => sum + available[manaType], 0);
}

function keyOf(available: Available): string {
  return MANA_TYPES.map((manaType) => available[manaType]).join(',');
}

function addInto(target: Available, amounts: Available, sign: number): void {
  for (const manaType of MANA_TYPES) target[manaType] += sign * amounts[manaType];
}

/**
 * Pays each symbol from `available`, or returns undefined when no payment
 * covers the cost. The result has the mana for each symbol in cost order.
 *
 * Colored and hybrid symbols are searched first, the ones with fewer
 * options before the others. Generic mana is counted last because any type
 * pays it.
 */
export function assignMana(
  requirements: SymbolRequirement[],
  available: Available,
): ManaType[][] | undefined {
  const colored = requirements
    .map((requirement, index) => ({ requirement, index }))
    .filter(({ requirement }) => requirement.options.length > 0)
    .sort((a, b) => a.requirement.options.length - b.requirement.options.length);
  const plainGeneric = requirements
    .filter((requirement) => requirement.options.length === 0)
    .reduce((sum, requirement) => sum + requirement.generic, 0);
  const chosen: (ManaType | undefined)[] = requirements.map(() => undefined);
  const left = { ...available };
  const failed = new Set<string>();

  const search = (step: number, genericNeeded: number): boolean => {
    if (step === colored.length) return total(left) >= genericNeeded;
    const key = `${step}|${genericNeeded}|${keyOf(left)}`;
    if (failed.has(key)) return false;
    const { requirement, index } = colored[step];
    for (const option of requirement.options) {
      if (left[option] === 0) continue;
      left[option]--;
      chosen[index] = option;
      if (search(step + 1, genericNeeded)) return true;
      left[option]++;
      chosen[index] = undefined;
    }
    if (requirement.generic > 0 && search(step + 1, genericNeeded + requirement.generic)) return true;
    failed.add(key);
    return false;
  };

  if (!search(0, plainGeneric)) return undefined;

  return requirements.map((requirement, index) => {
    const manaType = chosen[index];
    if (manaType) return [manaType];
    const paidWith: ManaType[] = [];
    for (let paid = 0; paid < requirement.generic; paid++) {
      const any = MANA_TYPES.find((candidate) => left[candidate] > 0);
      if (!any) break;
      left[any]--;
      paidWith.push(any);
    }
    return paidWith;
  });
}

interface SourceGroup<T> {
  /** The mana each ability adds. Every member lists its abilities in this order. */
  produced: Available[];
  /** CR 602.2b: what each ability sacrifices, in the order of `produced`. */
  sacrifices: (SacrificeNeed | undefined)[];
  keys: string[];
  members: T[][];
  /** How many mana types the group can add, used to tap the least flexible sources first. */
  flexibility: number;
}

type ManaView = (amounts: Available) => Available;

const SIGNATURE_SEPARATOR = '|';
const SACRIFICE_SEPARATOR = '/';
const SACRIFICED_SEPARATOR = ';';

/** CR 107.4b */
function genericOnlyAsOneType(requirements: SymbolRequirement[]): ManaView {
  const named = new Set(requirements.flatMap((requirement) => requirement.options));
  const [kept, ...merged] = MANA_TYPES.filter((manaType) => !named.has(manaType));
  if (merged.length === 0) return (amounts) => amounts;
  return (amounts) => {
    const view = { ...amounts };
    for (const manaType of merged) {
      view[kept] += view[manaType];
      view[manaType] = 0;
    }
    return view;
  };
}

/**
 * Puts permanents that add the same mana in one group, since tapping either
 * is the same. CR 602.2b: abilities that sacrifice from different permanents
 * are different abilities here.
 */
function groupSources<T>(sources: ManaSource<T>[], view: ManaView): SourceGroup<T>[] {
  const groups = new Map<string, SourceGroup<T>>();
  for (const source of sources) {
    const options = source.options.filter((option) => total(option.produced) > 0);
    if (options.length === 0) continue;
    const flexibility = MANA_TYPES.filter((manaType) => options.some((option) => option.produced[manaType] > 0)).length;
    const byKey = new Map<string, SourceOption<T>>();
    for (const option of options) {
      const produced = view(option.produced);
      const key = `${keyOf(produced)}${SACRIFICE_SEPARATOR}${sacrificeKey(option.sacrifice)}`;
      if (!byKey.has(key)) byKey.set(key, { ability: option.ability, produced, sacrifice: option.sacrifice });
    }
    const keys = [...byKey.keys()];
    const signature = [flexibility, ...[...keys].sort()].join(SIGNATURE_SEPARATOR);
    let group = groups.get(signature);
    if (!group) {
      const grouped = [...byKey.values()];
      group = {
        produced: grouped.map((option) => option.produced),
        sacrifices: grouped.map((option) => option.sacrifice),
        keys,
        members: [],
        flexibility,
      };
      groups.set(signature, group);
    }
    const abilities: T[] = [];
    for (const key of group.keys) {
      const option = byKey.get(key);
      if (option) abilities.push(option.ability);
    }
    group.members.push(abilities);
  }
  return [...groups.values()].sort((a, b) => a.flexibility - b.flexibility);
}

function mostFromOneTap<T>(groups: SourceGroup<T>[]): number {
  return Math.max(0, ...groups.flatMap((group) => group.produced.map(total)));
}

interface Demand {
  symbolsOnlyOneTypePays: Available;
  fewestManaForOtherSymbols: number;
}

function demandOf(requirements: SymbolRequirement[]): Demand {
  const demand: Demand = { symbolsOnlyOneTypePays: emptyAvailable(), fewestManaForOtherSymbols: 0 };
  for (const { options, generic } of requirements) {
    if (options.length === 1 && generic === 0) demand.symbolsOnlyOneTypePays[options[0]]++;
    else demand.fewestManaForOtherSymbols += options.length > 0 ? 1 : generic;
  }
  return demand;
}

function missingMana(demand: Demand, left: Available): number {
  let missing = 0;
  let spare = 0;
  for (const manaType of MANA_TYPES) {
    const extra = left[manaType] - demand.symbolsOnlyOneTypePays[manaType];
    if (extra < 0) missing -= extra;
    else spare += extra;
  }
  return missing + Math.max(0, demand.fewestManaForOtherSymbols - spare);
}

function mostManaFor(requirements: SymbolRequirement[]): number {
  return requirements.reduce(
    (sum, requirement) => sum + Math.max(requirement.options.length > 0 ? 1 : 0, requirement.generic),
    0,
  );
}

/**
 * The lowest cost index of a colored symbol that `produced` can pay, so the
 * plan taps for the cost in the order it is printed. Mana for generic only
 * comes after every colored symbol.
 */
function tapRank(requirements: SymbolRequirement[], produced: Available): number {
  const index = requirements.findIndex(
    (requirement) => requirement.options.some((option) => produced[option] > 0),
  );
  return index === -1 ? requirements.length : index;
}

/**
 * The fewest mana abilities, at most one per permanent, whose mana together
 * with `available` pays the cost. Returns them in the order to activate, or
 * undefined when no choice of abilities pays the cost. With `costOf`, a plan
 * that only taps comes before one with another cost, and a plan that gives
 * up no permanent comes before one that does. CR 602.2b, 601.2h: the
 * abilities of a plan that sacrifice permanents each sacrifice different
 * ones.
 */
export function planSources<T>(
  requirements: SymbolRequirement[],
  available: Available,
  sources: ManaSource<T>[],
  costOf?: (ability: T) => number,
): T[] | undefined {
  if (costOf === undefined) return fewestTaps(requirements, available, sources);
  const tiers = [...new Set(sources.flatMap((source) => source.options.map((option) => costOf(option.ability))))]
    .sort((a, b) => a - b);
  if (tiers.length === 0) return fewestTaps(requirements, available, sources);
  for (const tier of tiers) {
    const affordable = sources
      .map((source) => ({
        options: source.options.filter((option) => costOf(option.ability) <= tier),
      }))
      .filter((source) => source.options.length > 0);
    const plan = fewestTaps(requirements, available, affordable);
    if (plan) return plan;
  }
  return undefined;
}

function fewestTaps<T>(
  requirements: SymbolRequirement[],
  available: Available,
  sources: ManaSource<T>[],
): T[] | undefined {
  const view = genericOnlyAsOneType(requirements);
  const groups = groupSources(sources, view);
  const membersFrom = groups.map((_, index) =>
    groups.slice(index).reduce((sum, group) => sum + group.members.length, 0),
  );
  const left = { ...view(available) };
  const demand = demandOf(requirements);
  const mostPerTap = mostFromOneTap(groups);
  const picked: { ability: T; produced: Available }[] = [];
  const sacrificed: SacrificeNeed[] = [];

  const search = (
    groupIndex: number,
    optionIndex: number,
    used: number,
    tapsLeft: number,
    failed: Set<string>,
  ): boolean => {
    if (missingMana(demand, left) > tapsLeft * mostPerTap) return false;
    if (tapsLeft === 0) return assignMana(requirements, left) !== undefined;
    if (groupIndex === groups.length || membersFrom[groupIndex] - used < tapsLeft) return false;
    const sacrificedKey = sacrificed.map(sacrificeKey).join(SACRIFICED_SEPARATOR);
    const key = `${groupIndex}|${optionIndex}|${used}|${tapsLeft}|${keyOf(left)}|${sacrificedKey}`;
    if (failed.has(key)) return false;
    const group = groups[groupIndex];
    let found: boolean;
    if (optionIndex === group.produced.length) {
      found = search(groupIndex + 1, 0, 0, tapsLeft, failed);
    } else {
      found = false;
      if (used < group.members.length) {
        const produced = group.produced[optionIndex];
        const sacrifice = group.sacrifices[optionIndex];
        if (sacrifice) sacrificed.push(sacrifice);
        if (!sacrifice || assignSacrifices(sacrificed) !== undefined) {
          addInto(left, produced, 1);
          picked.push({ ability: group.members[used][optionIndex], produced });
          found = search(groupIndex, optionIndex, used + 1, tapsLeft - 1, failed);
          if (!found) {
            picked.pop();
            addInto(left, produced, -1);
          }
        }
        if (sacrifice && !found) sacrificed.pop();
      }
      found ||= search(groupIndex, optionIndex + 1, used, tapsLeft, failed);
    }
    if (!found) failed.add(key);
    return found;
  };

  const missing = missingMana(demand, left);
  const fewestTaps = missing === 0 ? 0 : Math.ceil(missing / mostPerTap);
  const mostTaps = Math.min(membersFrom[0] ?? 0, mostManaFor(requirements));
  for (let taps = fewestTaps; taps <= mostTaps; taps++) {
    if (search(0, 0, 0, taps, new Set())) {
      return picked
        .map((entry, order) => ({ ...entry, order, rank: tapRank(requirements, entry.produced) }))
        .sort((a, b) => a.rank - b.rank || total(b.produced) - total(a.produced) || a.order - b.order)
        .map((entry) => entry.ability);
    }
  }
  return undefined;
}
