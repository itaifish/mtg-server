import { useCallback, useState } from 'react';
import { useGameActions } from '@/hooks/useGameActions';
import { useGameStore } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';
import { useSacrificeCandidates } from './ManaAbilityChoice';
import type { SacrificeCandidate } from '@/utils/abilityManaSources';
import type { LegalAction } from '@/types/models';

interface AbilityRef {
  objectId: number;
  abilityIndex: number;
}

/** The sacrifice a mana ability waits on, with the permanents the player may choose from. */
export interface PendingManaSacrifice {
  sourceName: string;
  candidates: SacrificeCandidate[];
  choose: (objectId: number) => void;
  cancel: () => void;
}

export interface ManaAbilityTap {
  /** Taps a permanent clicked on the battlefield for its mana ability. */
  tapPermanent: (objectId: number) => void;
  /** Activates one mana ability, sending `chosenPermanent` when it is one the ability may sacrifice. */
  activate: (objectId: number, abilityIndex: number, chosenPermanent?: number) => void;
  pendingSacrifice: PendingManaSacrifice | null;
}

const abilityIndexOf = (ability: LegalAction) => ability.abilityIndex ?? 0;

/**
 * CR 602.2b, 601.2h: activates mana abilities from the battlefield and the
 * action bar. An ability with one permanent to sacrifice sends it, and one
 * with several waits for the player to choose.
 */
export function useManaAbilityTap(manaAbilities: readonly LegalAction[]): ManaAbilityTap {
  const { activateManaAbility } = useGameActions();
  const candidatesOf = useSacrificeCandidates();
  const battlefield = useGameStore((s) => s.gameState?.battlefield);
  const [choosing, setChoosing] = useState<AbilityRef | null>(null);

  const send = useCallback((objectId: number, abilityIndex: number, chosenPermanent: number | undefined) => {
    if (chosenPermanent === undefined) void activateManaAbility(objectId, abilityIndex);
    else void activateManaAbility(objectId, abilityIndex, chosenPermanent);
  }, [activateManaAbility]);

  const activateListed = useCallback((ability: LegalAction, chosenPermanent?: number) => {
    const objectId = ability.objectId!;
    const abilityIndex = abilityIndexOf(ability);
    const candidates = candidatesOf(ability);
    const chosen = candidates.some((candidate) => candidate.objectId === chosenPermanent) ? chosenPermanent : undefined;
    if (chosen === undefined && candidates.length > 1) {
      setChoosing({ objectId, abilityIndex });
      return;
    }
    setChoosing(null);
    send(objectId, abilityIndex, chosen ?? candidates[0]?.objectId);
  }, [candidatesOf, send]);

  const activate = useCallback((objectId: number, abilityIndex: number, chosenPermanent?: number) => {
    const ability = manaAbilities.find((action) =>
      action.objectId === objectId && abilityIndexOf(action) === abilityIndex);
    if (ability) activateListed(ability, chosenPermanent);
    else send(objectId, abilityIndex, chosenPermanent);
  }, [manaAbilities, activateListed, send]);

  const tapPermanent = useCallback((objectId: number) => {
    const abilities = manaAbilities.filter((action) => action.objectId === objectId);
    if (abilities.length === 1) activateListed(abilities[0]);
    else if (abilities.length > 1) useUiStore.getState().setManaAbilityPicker({ objectId, abilities });
  }, [manaAbilities, activateListed]);

  const choosingAbility = choosing
    ? manaAbilities.find((action) =>
      action.objectId === choosing.objectId && abilityIndexOf(action) === choosing.abilityIndex)
    : undefined;
  const candidates = choosingAbility ? candidatesOf(choosingAbility) : [];
  const pendingSacrifice = choosing && candidates.length > 1
    ? {
      sourceName: battlefield?.find((permanent) => permanent.objectId === choosing.objectId)?.name
        ?? `#${choosing.objectId}`,
      candidates,
      choose: (chosen: number) => {
        setChoosing(null);
        send(choosing.objectId, choosing.abilityIndex, chosen);
      },
      cancel: () => setChoosing(null),
    }
    : null;

  return { tapPermanent, activate, pendingSacrifice };
}
