import type { SpellTarget } from '@/types/actions';
import type { GetGameStateResponse } from '@/types/api';
import type { TargetRequirement } from '@/types/models';

const TARGET_MANA_VALUE_AT_MOST_X = /\btarget\b[^.]*\bwith mana value X or less\b(?![^.]*\bwhere X is\b)/;

export const X_TARGET_NOTE = 'The target needs mana value X or less.';

/**
 * CR 601.2b, 601.2c: whether the text of a spell or ability limits its
 * targets to mana value X or less, as Tameshi's "target artifact or
 * enchantment card with mana value X or less" does. X is announced before
 * the targets are chosen, and the legal action lists the targets for any X.
 */
export function targetsLimitedByX(text: string | undefined): boolean {
  return text !== undefined && TARGET_MANA_VALUE_AT_MOST_X.test(text);
}

export function targetManaValue(gameState: GetGameStateResponse, target: SpellTarget): number | undefined {
  if (!('object' in target)) return undefined;
  const { objectId } = target.object;
  const cards = [
    ...(gameState.hand ?? []),
    ...(gameState.exile ?? []),
    ...(gameState.graveyards ?? []).flatMap((zone) => zone.cards),
  ];
  return cards.find((card) => card.objectId === objectId)?.manaValue;
}

export function limitTargetsToX(
  requirements: readonly TargetRequirement[],
  gameState: GetGameStateResponse,
  x: number,
): TargetRequirement[] {
  return requirements.map((requirement) => requirement.legalTargets === undefined
    ? requirement
    : {
      ...requirement,
      legalTargets: requirement.legalTargets.filter((target) => (targetManaValue(gameState, target) ?? x) <= x),
    });
}

export function smallestTargetX(
  requirements: readonly TargetRequirement[],
  gameState: GetGameStateResponse,
): number | undefined {
  const values = (requirements[0]?.legalTargets ?? []).map((target) => targetManaValue(gameState, target));
  if (values.length === 0 || values.includes(undefined)) return undefined;
  return Math.min(...values.filter((value) => value !== undefined));
}

export function xTargetHint(x: number): string {
  return `X is ${x}, so only targets with mana value ${x} or less are listed.`;
}
