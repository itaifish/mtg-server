import { CastWay, LegalActionType } from '@/types/enums';
import type { AlternativeCost, LegalAction, OptionalCost } from '@/types/models';

/** CR 118.9: what the server says casting `objectId` for `way` costs now, or undefined when it lists no such cost. */
export function alternativeCostOf(
  legalActions: readonly LegalAction[],
  objectId: number | undefined,
  way: CastWay,
): string[] | undefined {
  const cast = legalActions.find(
    (action) => action.actionType === LegalActionType.CAST_SPELL && action.objectId === objectId,
  );
  return cast?.alternativeCosts?.find((cost) => cost.castWay === way)?.manaCost;
}

/** The words on the button that casts a card for an alternative cost. */
export const ALTERNATIVE_COST_LABELS = {
  NORMAL: 'Mana cost',
  DASH: 'Dash',
  ESCAPE: 'Escape',
  EVOKE: 'Evoke',
  WARP: 'Warp',
  SACRIFICE: 'Sacrifice permanents',
  BESTOW: 'Bestow',
  FLASHBACK: 'Flashback',
  IMPENDING: 'Impending',
  PITCH: 'Exile cards from hand',
  SPECTACLE: 'Spectacle',
} as const satisfies Record<CastWay, string>;

const COST_CONDITIONS: Partial<Record<CastWay, string>> = {
  // CR 702.137a
  SPECTACLE: 'You can pay the spectacle cost because an opponent lost life this turn.',
};

export function alternativeCostCondition(way: CastWay): string | undefined {
  return COST_CONDITIONS[way];
}

/**
 * CR 118.9: the costs other than the mana cost and bestow that the server
 * lists for casting `objectId` now. The casting overlay asks about bestow
 * in a separate step.
 */
export function otherAlternativeCosts(
  legalActions: readonly LegalAction[],
  objectId: number | undefined,
): AlternativeCost[] {
  const cast = legalActions.find(
    (action) => action.actionType === LegalActionType.CAST_SPELL && action.objectId === objectId,
  );
  return (cast?.alternativeCosts ?? []).filter((cost) => cost.castWay !== CastWay.BESTOW);
}

const ONE_WAY = 1;

/**
 * CR 118.9: the alternative cost that is the one way to cast a card, or null.
 * The server lists the flashback cost of a card in a graveyard both as the
 * cost of the cast and as its one alternative cost.
 */
export function onlyAlternativeCost(
  costs: readonly AlternativeCost[],
  listedCost: readonly string[],
): AlternativeCost | null {
  if (costs.length !== ONE_WAY) return null;
  const [cost] = costs;
  const same = cost.manaCost.length === listedCost.length
    && cost.manaCost.every((symbol, index) => symbol === listedCost[index]);
  return same ? cost : null;
}

const NO_X = 0;

/**
 * CR 107.3, 118.9: the largest X worth announcing for a spell that an
 * alternative cost with no mana can pay, such as Disrupting Shoal's "exile a
 * blue card with mana value X from your hand". The exiled card sets X, so the
 * cap is the largest mana value among the other cards in hand. Zero when every
 * listed alternative cost needs mana.
 */
export function freeAlternativeXLimit(costs: readonly AlternativeCost[], otherHandManaValues: readonly number[]): number {
  if (!costs.some((cost) => cost.manaCost.length === 0)) return NO_X;
  return Math.max(NO_X, ...otherHandManaValues);
}

const NO_OPTIONAL_COSTS: OptionalCost[] = [];

/** CR 601.2b: the optional additional costs the server lists for casting `objectId`. */
export function optionalCostsOf(
  legalActions: readonly LegalAction[],
  objectId: number | undefined,
): OptionalCost[] {
  const cast = legalActions.find(
    (action) => action.actionType === LegalActionType.CAST_SPELL && action.objectId === objectId,
  );
  return cast?.optionalCosts ?? NO_OPTIONAL_COSTS;
}
