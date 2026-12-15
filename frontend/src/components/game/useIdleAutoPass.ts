import { useEffect, useRef } from 'react';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import { makeAffordabilityCheck } from '@/utils/affordability';
import { emptyCombatDeclaration, shouldSkipStep } from '@/utils/idleAutoPass';
import type { EmptyCombatDeclaration } from '@/utils/idleAutoPass';
import { EMPTY_POOL } from './ManaPoolDisplay';

interface IdleAutoPassOptions {
  hasPriority: boolean;
  onPassPriority: () => void;
  /** Declares no attackers or no blockers, when the player has no creature for it. */
  onDeclareNone: (declaration: EmptyCombatDeclaration) => void;
}

/**
 * Passes priority for the player in steps where "Skip idle steps" says there
 * is nothing for them to do. It passes at most once per game state, and only
 * when the legal actions were fetched for that state.
 */
export function useIdleAutoPass({ hasPriority, onPassPriority, onDeclareNone }: IdleAutoPassOptions) {
  const enabled = useUiStore((s) => s.autoPassWhenIdle);
  const phaseStops = useUiStore((s) => s.phaseStops);
  const playerId = useLobbyStore((s) => s.playerId);
  const gameState = useGameStore((s) => s.gameState);
  const legalActions = useGameStore((s) => s.legalActions);
  const actionsActionCount = useGameStore((s) => s.legalActionsActionCount);
  const isSubmitting = useGameStore((s) => s.isSubmitting);
  const lastPassedAt = useRef<number | null>(null);

  useEffect(() => {
    if (!enabled || !hasPriority || isSubmitting || !gameState || gameState.pendingDecision) return;
    const { actionCount } = gameState;
    if (actionsActionCount !== actionCount || lastPassedAt.current === actionCount) return;
    const emptyDeclaration = playerId ? emptyCombatDeclaration(legalActions, gameState.battlefield ?? [], playerId) : null;
    if (emptyDeclaration) {
      lastPassedAt.current = actionCount;
      onDeclareNone(emptyDeclaration);
      return;
    }
    const me = gameState.players.find((player) => player.playerId === playerId);
    const skip = shouldSkipStep({
      actions: legalActions,
      isMyTurn: gameState.activePlayerId === playerId,
      stackIsEmpty: (gameState.stack ?? []).length === 0,
      phase: gameState.phase,
      phaseStops,
      creaturesAttacking: (gameState.combat?.attackers ?? []).length > 0,
      isAffordable: makeAffordabilityCheck(me?.manaPool ?? EMPTY_POOL, legalActions, me?.lifeTotal),
    });
    if (!skip) return;
    lastPassedAt.current = actionCount;
    onPassPriority();
  }, [enabled, hasPriority, isSubmitting, gameState, actionsActionCount, legalActions, phaseStops, playerId, onPassPriority, onDeclareNone]);
}
