import { CastWay, LegalActionType } from '@/types/enums';
import type { AlternativeCost, LegalAction } from '@/types/models';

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
} as const satisfies Record<CastWay, string>;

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
