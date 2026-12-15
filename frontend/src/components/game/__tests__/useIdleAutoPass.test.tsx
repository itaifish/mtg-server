import { beforeEach, describe, expect, it, vi } from 'vitest';
import { renderHook } from '@testing-library/react';
import { useGameStore } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { LegalActionType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction } from '@/types/models';
import { useIdleAutoPass } from '../useIdleAutoPass';

const PASS_ONLY = [{ actionType: LegalActionType.PASS_PRIORITY }] as LegalAction[];
const CAN_PLAY_LAND = [
  { actionType: LegalActionType.PASS_PRIORITY },
  { actionType: LegalActionType.PLAY_LAND, objectId: 1 },
] as LegalAction[];

function setGame(actionCount: number, legalActions: LegalAction[], legalActionsActionCount = actionCount) {
  useGameStore.setState({
    gameState: { actionCount, phase: 'PRECOMBAT_MAIN', activePlayerId: 'alice', players: [{ playerId: 'alice', lifeTotal: 20 }] } as GetGameStateResponse,
    legalActions,
    legalActionsActionCount,
    isSubmitting: false,
  });
}

describe('useIdleAutoPass', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    useUiStore.setState({ autoPassWhenIdle: true, phaseStops: [] });
    useLobbyStore.setState({ playerId: 'alice' });
  });

  it('passes once when passing is all the player can do', () => {
    const pass = vi.fn();
    setGame(5, PASS_ONLY);
    const { rerender } = renderHook(() => useIdleAutoPass({ hasPriority: true, onPassPriority: pass, onDeclareNone: vi.fn() }));
    rerender();
    expect(pass).toHaveBeenCalledTimes(1);
  });

  it('does not pass when the player has a play', () => {
    const pass = vi.fn();
    setGame(5, CAN_PLAY_LAND);
    renderHook(() => useIdleAutoPass({ hasPriority: true, onPassPriority: pass, onDeclareNone: vi.fn() }));
    expect(pass).not.toHaveBeenCalled();
  });

  it('waits for legal actions that belong to the current state', () => {
    const pass = vi.fn();
    setGame(6, PASS_ONLY, 5);
    renderHook(() => useIdleAutoPass({ hasPriority: true, onPassPriority: pass, onDeclareNone: vi.fn() }));
    expect(pass).not.toHaveBeenCalled();
  });

  it('does nothing without priority or when turned off', () => {
    const pass = vi.fn();
    setGame(5, PASS_ONLY);
    renderHook(() => useIdleAutoPass({ hasPriority: false, onPassPriority: pass, onDeclareNone: vi.fn() }));
    useUiStore.setState({ autoPassWhenIdle: false });
    renderHook(() => useIdleAutoPass({ hasPriority: true, onPassPriority: pass, onDeclareNone: vi.fn() }));
    expect(pass).not.toHaveBeenCalled();
  });
});
