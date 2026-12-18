import { useCallback, useState } from 'react';
import { useApiClient } from '@/api/hooks';
import { StaleStateError, useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useToastStore } from '@/stores/toastStore';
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
  createRevealOpeningHand,
  createConcede,
  createSetAutoPass,
} from '@/types/actions';
import type { ActionInput, MakeChoiceAction, SpellTarget } from '@/types/actions';
import type { AttackerEntry, BlockerEntry, SymbolPaymentEntry } from '@/types/models';
import { AutoPassMode } from '@/types/enums';
import type { CastWay, GamePhase } from '@/types/enums';
import { manaAbilitySacrifice } from '@/utils/abilityManaSources';

export const GAME_CHANGED_NOTICE = 'The game changed, please check again.';

/**
 * Whether an action is a decision about the state on screen. The server
 * applies such an action only when the game is still at that state.
 */
const AppliesTo = {
  SEEN_STATE: 'seenState',
  ANY_STATE: 'anyState',
} as const;
type AppliesTo = (typeof AppliesTo)[keyof typeof AppliesTo];

interface UseGameActionsReturn {
  isLoading: boolean;
  error: string | null;
  passPriority: () => Promise<void>;
  playLand: (objectId: number) => Promise<void>;
  castSpell: (
    objectId: number,
    manaPayment: SymbolPaymentEntry[],
    targets?: SpellTarget[],
    x?: number,
    castWay?: CastWay,
    optionalCosts?: number[],
  ) => Promise<void>;
  /**
   * CR 605.3a, 601.2h: the mana ability sacrifices `chosenPermanent` when it
   * is one of the ability's candidates. While a spell or ability is being
   * paid for, the action names its object, and the sacrifice is never that object.
   */
  activateManaAbility: (objectId: number, abilityIndex: number, chosenPermanent?: number) => Promise<void>;
  activateAbility: (objectId: number, abilityIndex: number, manaPayment: SymbolPaymentEntry[], targets?: SpellTarget[]) => Promise<void>;
  declareAttackers: (attackers: AttackerEntry[]) => Promise<void>;
  declareBlockers: (blockers: BlockerEntry[]) => Promise<void>;
  chooseFirstPlayer: (playerId: string) => Promise<void>;
  keepHand: (cardsToBottom?: number[]) => Promise<void>;
  mulligan: () => Promise<void>;
  revealOpeningHand: (objectId: number) => Promise<void>;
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
    async (actionCreator: () => ActionInput, appliesTo: AppliesTo = AppliesTo.SEEN_STATE) => {
      if (!gameId || !playerId) return;
      setIsLoading(true);
      setError(null);
      const seenActionCount = appliesTo === AppliesTo.SEEN_STATE
        ? useGameStore.getState().gameState?.actionCount
        : undefined;
      try {
        await submitAction(client, gameId, playerId, actionCreator(), holdPriority || undefined, seenActionCount);
      } catch (e) {
        if (e instanceof StaleStateError) {
          // The store has refreshed. A cast planned on the old state is dropped with it.
          const ui = useUiStore.getState();
          ui.exitTargetingMode();
          ui.cancelCasting();
          useToastStore.getState().showNotice(GAME_CHANGED_NOTICE);
        } else {
          setError(e instanceof Error ? e.message : 'Action failed');
        }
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
    passPriority: useCallback(() => {
      const ui = useUiStore.getState();
      ui.exitTargetingMode();
      ui.cancelCasting();
      return submit(createPassPriority);
    }, [submit]),
    playLand: useCallback((objectId: number) => submit(() => createPlayLand(objectId)), [submit]),
    castSpell: useCallback(
      (
        objectId: number,
        manaPayment: SymbolPaymentEntry[],
        targets?: SpellTarget[],
        x?: number,
        castWay?: CastWay,
        optionalCosts?: number[],
      ) => submit(() => createCastSpell(objectId, manaPayment, targets, undefined, x, castWay, optionalCosts)),
      [submit],
    ),
    activateManaAbility: useCallback(
      (objectId: number, abilityIndex: number, chosenPermanent?: number) =>
        submit(() => {
          const { legalActions, gameState } = useGameStore.getState();
          return createActivateManaAbility(objectId, abilityIndex, manaAbilitySacrifice({
            legalActions,
            objectId,
            abilityIndex,
            payingFor: useUiStore.getState().pendingCast?.objectId,
            chosenPermanent,
            battlefield: gameState?.battlefield,
          }));
        }),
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
    revealOpeningHand: useCallback(
      (objectId: number) => submit(() => createRevealOpeningHand(objectId)),
      [submit],
    ),
    concede: useCallback(() => submit(createConcede, AppliesTo.ANY_STATE), [submit]),
    answerDecision: answerWith,
    makeChoice: useCallback(
      (yesNo: boolean) => answerWith({ yesNo: { value: yesNo } }),
      [answerWith],
    ),
    setAutoPass: useCallback(
      (mode: AutoPassMode, stopAtPhase?: GamePhase) => submit(
        () => createSetAutoPass(mode, stopAtPhase),
        // The server passes at once when a mode is turned on. Turning it off passes nothing.
        mode === AutoPassMode.NONE ? AppliesTo.ANY_STATE : AppliesTo.SEEN_STATE,
      ),
      [submit],
    ),
  };
}
