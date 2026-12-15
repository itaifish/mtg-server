import { ManaType } from '@/types/enums';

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
  members: T[][];
  /** How many mana types the group can add, used to tap the least flexible sources first. */
  flexibility: number;
}

/** Puts permanents that add the same mana in one group, since tapping either is the same. */
function groupSources<T>(sources: ManaSource<T>[]): SourceGroup<T>[] {
  const groups = new Map<string, SourceGroup<T>>();
  for (const source of sources) {
    const options = source.options.filter((option) => total(option.produced) > 0);
    if (options.length === 0) continue;
    const signature = options.map((option) => keyOf(option.produced)).join('|');
    let group = groups.get(signature);
    if (!group) {
      const produced = options.map((option) => option.produced);
      const flexibility = MANA_TYPES.filter((manaType) => produced.some((amounts) => amounts[manaType] > 0)).length;
      group = { produced, members: [], flexibility };
      groups.set(signature, group);
    }
    group.members.push(options.map((option) => option.ability));
  }
  return [...groups.values()].sort((a, b) => a.flexibility - b.flexibility);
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
 * undefined when no choice of abilities pays the cost.
 */
export function planSources<T>(
  requirements: SymbolRequirement[],
  available: Available,
  sources: ManaSource<T>[],
): T[] | undefined {
  const groups = groupSources(sources);
  const membersFrom = groups.map((_, index) =>
    groups.slice(index).reduce((sum, group) => sum + group.members.length, 0),
  );
  const left = { ...available };
  const picked: { ability: T; produced: Available }[] = [];

  const search = (
    groupIndex: number,
    optionIndex: number,
    used: number,
    tapsLeft: number,
    failed: Set<string>,
  ): boolean => {
    if (tapsLeft === 0) return assignMana(requirements, left) !== undefined;
    if (groupIndex === groups.length || membersFrom[groupIndex] - used < tapsLeft) return false;
    const key = `${groupIndex}|${optionIndex}|${used}|${tapsLeft}|${keyOf(left)}`;
    if (failed.has(key)) return false;
    const group = groups[groupIndex];
    let found: boolean;
    if (optionIndex === group.produced.length) {
      found = search(groupIndex + 1, 0, 0, tapsLeft, failed);
    } else {
      found = false;
      if (used < group.members.length) {
        const produced = group.produced[optionIndex];
        addInto(left, produced, 1);
        picked.push({ ability: group.members[used][optionIndex], produced });
        found = search(groupIndex, optionIndex, used + 1, tapsLeft - 1, failed);
        if (!found) {
          picked.pop();
          addInto(left, produced, -1);
        }
      }
      found ||= search(groupIndex, optionIndex + 1, used, tapsLeft, failed);
    }
    if (!found) failed.add(key);
    return found;
  };

  const sourceCount = membersFrom[0] ?? 0;
  for (let taps = 0; taps <= sourceCount; taps++) {
    if (search(0, 0, 0, taps, new Set())) {
      return picked
        .map((entry, order) => ({ ...entry, order, rank: tapRank(requirements, entry.produced) }))
        .sort((a, b) => a.rank - b.rank || total(b.produced) - total(a.produced) || a.order - b.order)
        .map((entry) => entry.ability);
    }
  }
  return undefined;
}
