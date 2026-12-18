import type { SpellTarget } from '@/types/actions';
import type { TargetRelation, TargetRequirement } from '@/types/models';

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
  /** CR 115.1, 601.2c: for each target in order, the relation to an earlier target that restricts it. */
  relations?: TargetRelations;
}

export type TargetRelations = readonly (TargetRelation | undefined)[];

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

/** CR 115.1, 601.2c: the relation of each requirement, in order. Undefined when no target depends on an earlier one. */
export function targetRelations(requirements: readonly TargetRequirement[]): (TargetRelation | undefined)[] | undefined {
  const relations = requirements.map((requirement) => requirement.relation);
  return relations.some((relation) => relation !== undefined) ? relations : undefined;
}

/**
 * CR 115.1, 601.2c: the targets `relation` allows with the earlier target in
 * `chosen`. Undefined when there is no relation or the earlier target is not
 * chosen yet.
 */
export function relatedTargets(
  relation: TargetRelation | undefined,
  chosen: readonly SpellTarget[],
): SpellTarget[] | undefined {
  const earlier = relation === undefined ? undefined : chosen[relation.ofTarget];
  if (relation === undefined || earlier === undefined) return undefined;
  return relation.choices.find((choice) => isSameTarget(choice.earlierTarget, earlier))?.legalTargets ?? [];
}

/** CR 115.1, 601.2c: `targets` without the ones `relation` rules out for the earlier target in `chosen`. */
export function withRelatedOnly(
  targets: readonly SpellTarget[],
  relation: TargetRelation | undefined,
  chosen: readonly SpellTarget[],
): SpellTarget[] {
  const related = relatedTargets(relation, chosen);
  return related === undefined ? [...targets] : targets.filter((target) => isListed(related, target));
}

function isLegalAt(
  legalTargets: readonly (readonly SpellTarget[])[],
  relations: TargetRelations | undefined,
  chosen: readonly SpellTarget[],
  slot: number,
  target: SpellTarget,
): boolean {
  return isListed(withRelatedOnly(legalTargets[slot] ?? [], relations?.[slot], chosen), target);
}

/** Whether the player can choose `target` as the next target. */
export function canChooseTarget(choice: TargetChoice, target: SpellTarget): boolean {
  if (choice.legalTargets === undefined) return true;
  const slot = choice.selectedTargets.length;
  return slot < choice.requiredTargets
    && isLegalAt(choice.legalTargets, choice.relations, choice.selectedTargets, slot, target);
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
  relations?: TargetRelations,
): SpellTarget[] {
  if (legalTargets === undefined) return [...selected];
  const firstIllegal = selected.findIndex((target, slot) => !isLegalAt(legalTargets, relations, selected, slot, target));
  return firstIllegal === -1 ? [...selected] : selected.slice(0, firstIllegal);
}
