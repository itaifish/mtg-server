import { useEffect, useRef } from 'react';
import { useApiClient } from '@/api/hooks';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import { createDeclareAttackers, createDeclareBlockers, createPassPriority } from '@/types/actions';
import type { ActionInput } from '@/types/actions';
import { makeAffordabilityCheck } from '@/utils/affordability';
import { emptyCombatDeclaration, holdsPriority, shouldSkipStep } from '@/utils/idleAutoPass';
import type { EmptyCombatDeclaration } from '@/utils/idleAutoPass';
import { EMPTY_POOL } from './ManaPoolDisplay';
import { usePlayPurposes } from './usePlayPurposes';

interface IdleAutoPassOptions {
  hasPriority: boolean;
}

const EMPTY_DECLARATION_ACTIONS = {
  attackers: () => createDeclareAttackers([]),
  blockers: () => createDeclareBlockers([]),
} as const satisfies Record<EmptyCombatDeclaration, () => ActionInput>;

/**
 * Passes priority for the player in steps where "Skip idle steps" says there
 * is nothing for them to do, and declares no attackers or no blockers when the
 * player has no creature for it. It does not pass while "Hold Priority" keeps
 * priority on a spell or ability of the player. It acts at most once per game state, only
 * when the legal actions were computed on that state, and sends the state's
 * action count so the server refuses the action if the game has moved on.
 */
export function useIdleAutoPass({ hasPriority }: IdleAutoPassOptions) {
  const client = useApiClient();
  const enabled = useUiStore((s) => s.autoPassWhenIdle);
  const phaseStops = useUiStore((s) => s.phaseStops);
  const holdPriority = useUiStore((s) => s.holdPriority);
  const gameId = useLobbyStore((s) => s.gameId);
  const playerId = useLobbyStore((s) => s.playerId);
  const gameState = useGameStore((s) => s.gameState);
  const legalActions = useGameStore((s) => s.legalActions);
  const actionsActionCount = useGameStore((s) => s.legalActionsActionCount);
  const isSubmitting = useGameStore((s) => s.isSubmitting);
  const isCasting = useUiStore((s) => s.pendingCast !== null || s.targetingMode !== null);
  const submitAction = useGameStore((s) => s.submitAction);
  const { purposeOf, ready: purposesReady } = usePlayPurposes();
  const lastActedAt = useRef<number | null>(null);

  useEffect(() => {
    if (!enabled || !hasPriority || isSubmitting || !gameState || gameState.pendingDecision) return;
    if (!gameId || !playerId) return;
    // CR 500.4: a pass between two mana taps would end the step and empty the pool.
    if (isCasting) return;
    // CR 106.6: until the card text loads, a spell that only restricted mana pays for looks out of reach.
    if (!purposesReady) return;
    const { actionCount } = gameState;
    if (actionsActionCount !== actionCount || lastActedAt.current === actionCount) return;

    const submit = (action: ActionInput) => {
      lastActedAt.current = actionCount;
      // The store reports real failures itself, and a stale state only means
      // the next refresh decides again.
      submitAction(client, gameId, playerId, action, undefined, actionCount).catch(() => {});
    };

    const emptyDeclaration = emptyCombatDeclaration(legalActions, gameState.battlefield ?? [], playerId);
    if (emptyDeclaration) {
      submit(EMPTY_DECLARATION_ACTIONS[emptyDeclaration]());
      return;
    }
    if (holdsPriority(holdPriority, gameState.stack ?? [], playerId)) return;
    const me = gameState.players.find((player) => player.playerId === playerId);
    const skip = shouldSkipStep({
      actions: legalActions,
      isMyTurn: gameState.activePlayerId === playerId,
      stackIsEmpty: (gameState.stack ?? []).length === 0,
      phase: gameState.phase,
      phaseStops,
      creaturesAttacking: (gameState.combat?.attackers ?? []).length > 0,
      isAffordable: makeAffordabilityCheck(me?.manaPool ?? EMPTY_POOL, legalActions, me?.lifeTotal, purposeOf),
    });
    if (skip) submit(createPassPriority());
  }, [client, enabled, hasPriority, holdPriority, isSubmitting, isCasting, gameState, gameId, actionsActionCount, legalActions, phaseStops, playerId, submitAction, purposeOf, purposesReady]);
}
