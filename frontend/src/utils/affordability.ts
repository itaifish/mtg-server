import { LegalActionType } from '@/types/enums';
import type { LegalAction, ManaPoolInfo } from '@/types/models';
import { canPayManaCost, nextManaAbilityToTap, phyrexianSymbolCount, UNNAMED_PURPOSE } from './manaPayment';

/**
 * A quick guess at whether the mana pool plus the untapped mana sources
 * cover a cost. Each source is tried with every one of its abilities, so a
 * land that taps for red or white pays a white symbol. It ignores spending
 * restrictions (Eldrazi Temple mana, for example), so treat false as
 * "probably not" rather than "cannot".
 */
export function makeAffordabilityCheck(
  pool: ManaPoolInfo,
  legalActions: readonly LegalAction[],
  lifeTotal?: number,
): (manaCost: readonly string[]) => boolean {
  const manaAbilities = legalActions.filter((action) => action.actionType === LegalActionType.ACTIVATE_MANA_ABILITY);
  return (manaCost) => {
    const cost = [...manaCost];
    const choices = { x: 0, phyrexianLife: phyrexianSymbolCount(cost), purpose: UNNAMED_PURPOSE, lifeTotal };
    return canPayManaCost(cost, pool, choices)
      || nextManaAbilityToTap(cost, pool, manaAbilities, choices) !== undefined;
  };
}
