import { beforeEach, describe, expect, it, vi } from 'vitest';
import { renderHook } from '@testing-library/react';
import { useGameStore } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { createDeclareAttackers, createPassPriority } from '@/types/actions';
import { GamePhase, LegalActionType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction } from '@/types/models';
import { useIdleAutoPass } from '../useIdleAutoPass';

const client = vi.hoisted(() => ({}));
vi.mock('@/api/hooks', () => ({ useApiClient: () => client }));

const GAME_ID = 'game-1';
const PLAYER_ID = 'alice';
const ACTION_COUNT = 5;

const PASS_ONLY = [{ actionType: LegalActionType.PASS_PRIORITY }] as LegalAction[];
const CAN_PLAY_LAND = [
  { actionType: LegalActionType.PASS_PRIORITY },
  { actionType: LegalActionType.PLAY_LAND, objectId: 1 },
] as LegalAction[];
const MUST_DECLARE_ATTACKERS = [{ actionType: LegalActionType.DECLARE_ATTACKERS }] as LegalAction[];

const submitAction = vi.fn();

function setGame(
  actionCount: number,
  legalActions: LegalAction[],
  legalActionsActionCount = actionCount,
  phase: GamePhase = GamePhase.PRECOMBAT_MAIN,
) {
  useGameStore.setState({
    gameState: { gameId: GAME_ID, actionCount, phase, activePlayerId: PLAYER_ID, players: [{ playerId: PLAYER_ID, lifeTotal: 20 }] } as GetGameStateResponse,
    legalActions,
    legalActionsActionCount,
    isSubmitting: false,
    submitAction,
  });
}

describe('useIdleAutoPass', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    submitAction.mockReset().mockResolvedValue(undefined);
    useUiStore.setState({ autoPassWhenIdle: true, phaseStops: [] });
    useLobbyStore.setState({ gameId: GAME_ID, playerId: PLAYER_ID });
  });

  it('passes once, sending the action count of the state it saw', () => {
    setGame(ACTION_COUNT, PASS_ONLY);
    const { rerender } = renderHook(() => useIdleAutoPass({ hasPriority: true }));
    rerender();
    expect(submitAction).toHaveBeenCalledTimes(1);
    expect(submitAction).toHaveBeenCalledWith(client, GAME_ID, PLAYER_ID, createPassPriority(), undefined, ACTION_COUNT);
  });

  it('sends the action count with an automatic empty declaration', () => {
    setGame(ACTION_COUNT, MUST_DECLARE_ATTACKERS, ACTION_COUNT, GamePhase.DECLARE_ATTACKERS);
    renderHook(() => useIdleAutoPass({ hasPriority: true }));
    expect(submitAction).toHaveBeenCalledWith(client, GAME_ID, PLAYER_ID, createDeclareAttackers([]), undefined, ACTION_COUNT);
  });

  it('does not pass when the player has a play', () => {
    setGame(ACTION_COUNT, CAN_PLAY_LAND);
    renderHook(() => useIdleAutoPass({ hasPriority: true }));
    expect(submitAction).not.toHaveBeenCalled();
  });

  it('waits while the legal actions belong to another state', () => {
    setGame(ACTION_COUNT, PASS_ONLY, ACTION_COUNT + 1);
    renderHook(() => useIdleAutoPass({ hasPriority: true }));
    expect(submitAction).not.toHaveBeenCalled();
  });

  it('decides again on the next state after a stale rejection', async () => {
    submitAction.mockRejectedValueOnce(new Error('stale state'));
    setGame(ACTION_COUNT, PASS_ONLY);
    const { rerender } = renderHook(() => useIdleAutoPass({ hasPriority: true }));
    await Promise.resolve();
    setGame(ACTION_COUNT + 1, PASS_ONLY);
    rerender();
    expect(submitAction).toHaveBeenCalledTimes(2);
    expect(submitAction).toHaveBeenLastCalledWith(client, GAME_ID, PLAYER_ID, createPassPriority(), undefined, ACTION_COUNT + 1);
  });

  it('does nothing without priority or when turned off', () => {
    setGame(ACTION_COUNT, PASS_ONLY);
    renderHook(() => useIdleAutoPass({ hasPriority: false }));
    useUiStore.setState({ autoPassWhenIdle: false });
    renderHook(() => useIdleAutoPass({ hasPriority: true }));
    expect(submitAction).not.toHaveBeenCalled();
  });
});
