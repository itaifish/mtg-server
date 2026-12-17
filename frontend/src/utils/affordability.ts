import { LegalActionType } from '@/types/enums';
import type { LegalAction, ManaPoolInfo } from '@/types/models';
import { manaAbilitiesPayingFor } from './abilityManaSources';
import { canPayManaCost, nextManaAbilityToTap, phyrexianSymbolCount, UNNAMED_PURPOSE } from './manaPayment';
import type { SpendPurpose } from './manaPayment';

export type AffordabilityCheck = (manaCost: readonly string[], play?: LegalAction) => boolean;

export type PurposeOf = (play: LegalAction) => SpendPurpose;

/**
 * A quick guess at whether the mana pool plus the untapped mana sources
 * cover a cost. Each source is tried with every one of its abilities, so a
 * land that taps for red or white pays a white symbol. Mana with a spending
 * restriction (CR 106.6) counts only for a play that `purposeOf` says it
 * can pay for. Without `purposeOf` such mana pays for nothing, so treat
 * false as "probably not" rather than "cannot".
 */
export function makeAffordabilityCheck(
  pool: ManaPoolInfo,
  legalActions: readonly LegalAction[],
  lifeTotal?: number,
  purposeOf?: PurposeOf,
): AffordabilityCheck {
  const manaAbilities = legalActions.filter((action) => action.actionType === LegalActionType.ACTIVATE_MANA_ABILITY);
  return (manaCost, play) => {
    const cost = [...manaCost];
    const purpose = play && purposeOf ? purposeOf(play) : UNNAMED_PURPOSE;
    const choices = { x: 0, phyrexianLife: phyrexianSymbolCount(cost), purpose, lifeTotal };
    return canPayManaCost(cost, pool, choices)
      || nextManaAbilityToTap(cost, pool, manaAbilitiesPayingFor(play, manaAbilities), choices) !== undefined;
  };
}
