import { LegalActionType } from '@/types/enums';
import type { PendingCast } from '@/stores/uiStore';
import { abilityLabel } from '@/utils/abilityLabel';
import { optionCost } from './playOptions';
import type { PlayOption } from './playOptions';

/** The cast or activation that choosing a spell or ability option starts. */
export function pendingCastOf(option: PlayOption): PendingCast {
  const { action, card } = option;
  return {
    objectId: action.objectId!,
    cardName: card?.name ?? option.label,
    manaValue: card?.manaValue ?? 0,
    manaCost: optionCost(option),
    targetRequirements: action.targetRequirements,
    fewestTargets: action.fewestTargets,
    ...(option.kind === LegalActionType.ACTIVATE_ABILITY
      ? { abilityIndex: action.abilityIndex ?? 0, abilityDescription: action.description ? abilityLabel(action.description) : undefined, abilityCosts: action.costs }
      : { targetCosts: action.targetCosts, targetCostNote: action.description, bestowTarget: action.bestowTarget }),
  };
}
