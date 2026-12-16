import type { SpellTarget } from '@/types/actions';
import type { TargetRequirement } from '@/types/models';

/** What a targeting step knows of the targets chosen so far. */
export interface TargetChoice {
  requiredTargets: number;
  selectedTargets: readonly SpellTarget[];
  /**
   * The server's legal targets, one list for each target in order. Absent
   * when an older server sent none, and every choice is then left to the
   * server to check.
   */
  legalTargets?: readonly (readonly SpellTarget[])[];
}

export function isSameTarget(a: SpellTarget, b: SpellTarget): boolean {
  if ('player' in a && 'player' in b) return a.player.playerId === b.player.playerId;
  if ('object' in a && 'object' in b) return a.object.objectId === b.object.objectId;
  return false;
}

function isListed(list: readonly SpellTarget[] | undefined, target: SpellTarget): boolean {
  return (list ?? []).some((legal) => isSameTarget(legal, target));
}

/**
 * The legal targets of each requirement, in order. Undefined when one of
 * them carries no list, because a partial set cannot check every choice.
 */
export function legalTargetLists(requirements: readonly TargetRequirement[]): SpellTarget[][] | undefined {
  const lists: SpellTarget[][] = [];
  for (const requirement of requirements) {
    if (requirement.legalTargets === undefined) return undefined;
    lists.push(requirement.legalTargets);
  }
  return lists;
}

/** Whether the player can choose `target` as the next target. */
export function canChooseTarget(choice: TargetChoice, target: SpellTarget): boolean {
  if (choice.legalTargets === undefined) return true;
  const slot = choice.selectedTargets.length;
  return slot < choice.requiredTargets && isListed(choice.legalTargets[slot], target);
}

/**
 * The chosen targets from the first one on that are each legal in the place
 * they now have. Taking a target out moves the later ones up one place, and
 * a target that is legal for the second requirement can be illegal for the
 * first.
 */
export function legalPrefix(
  selected: readonly SpellTarget[],
  legalTargets: readonly (readonly SpellTarget[])[] | undefined,
): SpellTarget[] {
  if (legalTargets === undefined) return [...selected];
  const firstIllegal = selected.findIndex((target, slot) => !isListed(legalTargets[slot], target));
  return firstIllegal === -1 ? [...selected] : selected.slice(0, firstIllegal);
}
