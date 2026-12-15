import { useCallback, useState } from 'react';
import { useApiClient } from '@/api/hooks';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import {
  createPassPriority,
  createPlayLand,
  createCastSpell,
  createActivateManaAbility,
  createActivateAbility,
  createDeclareAttackers,
  createDeclareBlockers,
  createChooseFirstPlayer,
  createKeepHand,
  createMulligan,
  createConcede,
  createSetAutoPass,
} from '@/types/actions';
import type { ActionInput, MakeChoiceAction, SpellTarget } from '@/types/actions';
import type { AttackerEntry, BlockerEntry, SymbolPaymentEntry } from '@/types/models';
import type { AutoPassMode, GamePhase } from '@/types/enums';

interface UseGameActionsReturn {
  isLoading: boolean;
  error: string | null;
  passPriority: () => Promise<void>;
  playLand: (objectId: number) => Promise<void>;
  castSpell: (objectId: number, manaPayment: SymbolPaymentEntry[], targets?: SpellTarget[], x?: number) => Promise<void>;
  activateManaAbility: (objectId: number, abilityIndex: number) => Promise<void>;
  activateAbility: (objectId: number, abilityIndex: number, manaPayment: SymbolPaymentEntry[], targets?: SpellTarget[]) => Promise<void>;
  declareAttackers: (attackers: AttackerEntry[]) => Promise<void>;
  declareBlockers: (blockers: BlockerEntry[]) => Promise<void>;
  chooseFirstPlayer: (playerId: string) => Promise<void>;
  keepHand: (cardsToBottom?: number[]) => Promise<void>;
  mulligan: () => Promise<void>;
  concede: () => Promise<void>;
  /** Answers the pending decision. The game store rethrows a refused answer, so `error` is set. */
  answerDecision: (answer: MakeChoiceAction) => Promise<void>;
  /** @deprecated Answer the pending yes/no decision with `answerDecision`. */
  makeChoice: (yesNo: boolean) => Promise<void>;
  setAutoPass: (mode: AutoPassMode, stopAtPhase?: GamePhase) => Promise<void>;
}

export function useGameActions(): UseGameActionsReturn {
  const client = useApiClient();
  const submitAction = useGameStore((s) => s.submitAction);
  const gameId = useLobbyStore((s) => s.gameId);
  const playerId = useLobbyStore((s) => s.playerId);
  const holdPriority = useUiStore((s) => s.holdPriority);
  const [isLoading, setIsLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const submit = useCallback(
    async (actionCreator: () => ActionInput) => {
      if (!gameId || !playerId) return;
      setIsLoading(true);
      setError(null);
      try {
        const action = actionCreator();
        if (holdPriority) {
          await submitAction(client, gameId, playerId, action, true);
        } else {
          await submitAction(client, gameId, playerId, action);
        }
      } catch (e) {
        setError(e instanceof Error ? e.message : 'Action failed');
      } finally {
        setIsLoading(false);
      }
    },
    [client, gameId, playerId, submitAction, holdPriority],
  );

  const answerWith = useCallback(
    (answer: MakeChoiceAction) => submit(() => ({ makeChoice: answer })),
    [submit],
  );

  return {
    isLoading,
    error,
    passPriority: useCallback(() => submit(createPassPriority), [submit]),
    playLand: useCallback((objectId: number) => submit(() => createPlayLand(objectId)), [submit]),
    castSpell: useCallback(
      (objectId: number, manaPayment: SymbolPaymentEntry[], targets?: SpellTarget[], x?: number) =>
        submit(() => createCastSpell(objectId, manaPayment, targets, undefined, x)),
      [submit],
    ),
    activateManaAbility: useCallback(
      (objectId: number, abilityIndex: number) =>
        submit(() => createActivateManaAbility(objectId, abilityIndex)),
      [submit],
    ),
    activateAbility: useCallback(
      (objectId: number, abilityIndex: number, manaPayment: SymbolPaymentEntry[], targets?: SpellTarget[]) =>
        submit(() => createActivateAbility(objectId, abilityIndex, targets, manaPayment)),
      [submit],
    ),
    declareAttackers: useCallback(
      (attackers: AttackerEntry[]) => submit(() => createDeclareAttackers(attackers)),
      [submit],
    ),
    declareBlockers: useCallback(
      (blockers: BlockerEntry[]) => submit(() => createDeclareBlockers(blockers)),
      [submit],
    ),
    chooseFirstPlayer: useCallback(
      (pid: string) => submit(() => createChooseFirstPlayer(pid)),
      [submit],
    ),
    keepHand: useCallback(
      (cardsToBottom?: number[]) => submit(() => createKeepHand(cardsToBottom)),
      [submit],
    ),
    mulligan: useCallback(() => submit(createMulligan), [submit]),
    concede: useCallback(() => submit(createConcede), [submit]),
    answerDecision: answerWith,
    makeChoice: useCallback(
      (yesNo: boolean) => answerWith({ yesNo: { value: yesNo } }),
      [answerWith],
    ),
    setAutoPass: useCallback(
      (mode: AutoPassMode, stopAtPhase?: GamePhase) => submit(() => createSetAutoPass(mode, stopAtPhase)),
      [submit],
    ),
  };
}
