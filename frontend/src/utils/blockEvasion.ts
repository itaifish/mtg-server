const FLYING = 'Flying';
const REACH = 'Reach';

interface HasKeywords {
  keywords?: readonly string[];
}

/** CR 702.9b: a creature with flying can't be blocked except by creatures with flying or reach. */
export function canBlockDespiteEvasion(blocker: HasKeywords, attacker: HasKeywords): boolean {
  if (!attacker.keywords?.includes(FLYING)) return true;
  return blocker.keywords?.includes(FLYING) === true || blocker.keywords?.includes(REACH) === true;
}
