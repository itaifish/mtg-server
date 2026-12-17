/** CR 602.2b: a cost that sacrifices `count` of the permanents in `candidates`. */
export interface SacrificeNeed {
  candidates: readonly number[];
  count: number;
}

export const NO_SACRIFICE: SacrificeNeed = { candidates: [], count: 0 };

const KEY_SEPARATOR = ',';

export function sacrificeKey(need: SacrificeNeed | undefined): string {
  if (!need) return '';
  return `${need.count}:${[...need.candidates].sort((a, b) => a - b).join(KEY_SEPARATOR)}`;
}

/**
 * CR 602.2b, 601.2h: gives every need its count of permanents, each
 * permanent to one need only, since a permanent is sacrificed once. Returns
 * the permanents of each need in the order of `needs`, or undefined when
 * the permanents do not cover every need. The first need takes the first
 * of its candidates that leaves enough for the others.
 */
export function assignSacrifices(needs: readonly SacrificeNeed[]): number[][] | undefined {
  const needOfSlot = needs.flatMap((need, index) => Array.from({ length: need.count }, () => index));
  const slotOfPermanent = new Map<number, number>();

  const place = (slot: number, visited: Set<number>): boolean => {
    for (const candidate of needs[needOfSlot[slot]].candidates) {
      if (visited.has(candidate)) continue;
      visited.add(candidate);
      const holder = slotOfPermanent.get(candidate);
      if (holder === undefined || place(holder, visited)) {
        slotOfPermanent.set(candidate, slot);
        return true;
      }
    }
    return false;
  };

  for (let slot = needOfSlot.length - 1; slot >= 0; slot--) {
    if (!place(slot, new Set())) return undefined;
  }
  const assigned: number[][] = needs.map(() => []);
  for (const [permanent, slot] of slotOfPermanent) assigned[needOfSlot[slot]].push(permanent);
  return assigned;
}
