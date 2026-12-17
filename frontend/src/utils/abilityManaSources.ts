import { LegalActionType } from '@/types/enums';
import type { AbilityCostInfo, AbilityCostKind, LegalAction } from '@/types/models';

/** After one of these costs is paid, the source is tapped or gone. */
const COSTS_THAT_USE_THE_SOURCE: ReadonlySet<AbilityCostKind> = new Set(['TAP', 'SACRIFICE_SELF']);

/** The source of an ability, with the costs of the ability other than mana. */
export interface AbilitySource {
  objectId?: number;
  costs?: readonly AbilityCostInfo[];
}

/**
 * The actions of `actions` that can help pay for the ability of `source`.
 * CR 602.2b: Urza's Saga tapped for {C} cannot pay the {T} of its
 * "{2}, {T}" ability, so the mana abilities of the source are left out when
 * the ability taps or sacrifices it.
 */
export function withoutManaOfSource<T extends LegalAction>(
  source: AbilitySource | null | undefined,
  actions: T[],
): T[] {
  const usesSource = (source?.costs ?? []).some((cost) => COSTS_THAT_USE_THE_SOURCE.has(cost.kind));
  if (!source || !usesSource) return actions;
  return actions.filter((action) =>
    action.actionType !== LegalActionType.ACTIVATE_MANA_ABILITY || action.objectId !== source.objectId);
}
