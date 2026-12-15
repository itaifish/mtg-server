import { LegalActionType } from '@/types/enums';
import type { LegalAction, ManaPoolInfo } from '@/types/models';
import { canPayManaCost, phyrexianSymbolCount, poolWithSources, UNNAMED_PURPOSE } from './manaPayment';

/**
 * A quick guess at whether the mana pool plus every untapped mana source
 * covers a cost. It ignores spending restrictions (Eldrazi Temple mana, for
 * example), so treat false as "probably not" rather than "cannot".
 */
export function makeAffordabilityCheck(
  pool: ManaPoolInfo,
  legalActions: readonly LegalAction[],
  lifeTotal?: number,
): (manaCost: readonly string[]) => boolean {
  const manaAbilities = legalActions.filter((action) => action.actionType === LegalActionType.ACTIVATE_MANA_ABILITY);
  const reachable = poolWithSources(pool, manaAbilities);
  return (manaCost) => canPayManaCost([...manaCost], reachable, {
    x: 0,
    phyrexianLife: phyrexianSymbolCount([...manaCost]),
    purpose: UNNAMED_PURPOSE,
    lifeTotal,
  });
}
