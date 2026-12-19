import { beforeEach, describe, expect, it, vi } from 'vitest';
import { renderHook } from '@testing-library/react';
import { useGameStore } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { createPassPriority } from '@/types/actions';
import { GamePhase, LegalActionType } from '@/types/enums';
import type { GetGameStateResponse, StackEntryInfo } from '@/types/api';
import type { LegalAction } from '@/types/models';
import { useIdleAutoPass } from '../useIdleAutoPass';

const client = vi.hoisted(() => ({}));
vi.mock('@/api/hooks', () => ({ useApiClient: () => client }));

const GAME_ID = 'game-1';
const PLAYER_ID = 'alice';
const OPPONENT_ID = 'bob';
const ACTION_COUNT = 5;
const PASS_ONLY = [{ actionType: LegalActionType.PASS_PRIORITY }] as LegalAction[];

const submitAction = vi.fn();

function spell(controller: string): StackEntryInfo {
  return { name: 'Desperate Ritual', controller, objectId: 9 };
}

function setStack(stack: StackEntryInfo[]) {
  useGameStore.setState({
    gameState: {
      gameId: GAME_ID,
      actionCount: ACTION_COUNT,
      phase: GamePhase.PRECOMBAT_MAIN,
      activePlayerId: PLAYER_ID,
      players: [{ playerId: PLAYER_ID, lifeTotal: 20 }],
      stack,
    } as GetGameStateResponse,
    legalActions: PASS_ONLY,
    legalActionsActionCount: ACTION_COUNT,
    isSubmitting: false,
    submitAction,
  });
}

describe('useIdleAutoPass with Hold Priority', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    submitAction.mockReset().mockResolvedValue(undefined);
    useUiStore.setState({ autoPassWhenIdle: true, phaseStops: [], holdPriority: true });
    useLobbyStore.setState({ gameId: GAME_ID, playerId: PLAYER_ID });
  });

  it('keeps priority on a spell of the player at the top of the stack', () => {
    setStack([spell(PLAYER_ID)]);
    renderHook(() => useIdleAutoPass({ hasPriority: true }));
    expect(submitAction).not.toHaveBeenCalled();
  });

  it('still passes on a spell of the opponent the player cannot answer', () => {
    setStack([spell(PLAYER_ID), spell(OPPONENT_ID)]);
    renderHook(() => useIdleAutoPass({ hasPriority: true }));
    expect(submitAction).toHaveBeenCalledWith(client, GAME_ID, PLAYER_ID, createPassPriority(), undefined, ACTION_COUNT);
  });

  it('passes on a spell of the player once Hold Priority is off', () => {
    useUiStore.setState({ holdPriority: false });
    setStack([spell(PLAYER_ID)]);
    renderHook(() => useIdleAutoPass({ hasPriority: true }));
    expect(submitAction).toHaveBeenCalledTimes(1);
  });
});
