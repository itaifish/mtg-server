import { LegalActionType } from '@/types/enums';
import type { LegalAction, ManaPoolInfo } from '@/types/models';
import { withoutManaOfSource } from './abilityManaSources';
import type { AbilitySource } from './abilityManaSources';
import { canPayManaCost, nextManaAbilityToTap, phyrexianSymbolCount, UNNAMED_PURPOSE } from './manaPayment';

/** Whether `manaCost` looks payable. `ability` is the ability the cost belongs to, when it is one. */
export type AffordabilityCheck = (manaCost: readonly string[], ability?: AbilitySource) => boolean;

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
): AffordabilityCheck {
  const manaAbilities = legalActions.filter((action) => action.actionType === LegalActionType.ACTIVATE_MANA_ABILITY);
  return (manaCost, ability) => {
    const cost = [...manaCost];
    const choices = { x: 0, phyrexianLife: phyrexianSymbolCount(cost), purpose: UNNAMED_PURPOSE, lifeTotal };
    return canPayManaCost(cost, pool, choices)
      || nextManaAbilityToTap(cost, pool, withoutManaOfSource(ability, manaAbilities), choices) !== undefined;
  };
}
