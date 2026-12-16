import { LegalActionType } from '@/types/enums';
import type { CastWay } from '@/types/enums';
import type { LegalAction } from '@/types/models';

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
