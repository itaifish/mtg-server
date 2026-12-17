import { beforeEach, describe, expect, it, vi } from 'vitest';
import { renderHook } from '@testing-library/react';
import { useGameStore } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GamePhase, LegalActionType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction } from '@/types/models';
import { useIdleAutoPass } from '../useIdleAutoPass';

const client = vi.hoisted(() => ({}));
vi.mock('@/api/hooks', () => ({ useApiClient: () => client }));

const submitAction = vi.fn();
const ACTION_COUNT = 4;

const OPENING_HAND_ACTIONS: LegalAction[] = [
  { actionType: LegalActionType.PASS_PRIORITY },
  {
    actionType: LegalActionType.REVEAL_OPENING_HAND,
    objectId: 11,
    description: 'Begin the game with Leyline of the Guildpact on the battlefield',
  },
];

describe('useIdleAutoPass opening hand', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    submitAction.mockReset().mockResolvedValue(undefined);
    useUiStore.setState({ autoPassWhenIdle: true, phaseStops: [] });
    useLobbyStore.setState({ gameId: 'game-1', playerId: 'alice' });
    useGameStore.setState({
      gameState: {
        gameId: 'game-1',
        actionCount: ACTION_COUNT,
        phase: GamePhase.UNTAP,
        activePlayerId: 'alice',
        players: [{ playerId: 'alice', lifeTotal: 20 }],
      } as GetGameStateResponse,
      legalActions: OPENING_HAND_ACTIONS,
      legalActionsActionCount: ACTION_COUNT,
      isSubmitting: false,
      submitAction,
    });
  });

  it('does not pass through the opening-hand window', () => {
    renderHook(() => useIdleAutoPass({ hasPriority: true }));
    expect(submitAction).not.toHaveBeenCalled();
  });
});
