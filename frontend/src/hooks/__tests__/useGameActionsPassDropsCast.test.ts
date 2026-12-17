import { describe, it, expect, vi, beforeEach } from 'vitest';
import { renderHook, act } from '@testing-library/react';
import { useGameActions } from '../useGameActions';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import { LegalActionType } from '@/types/enums';
import type { MtgApiClient } from '@/api/client';

const SPELL_SNARE = 31;
const mockSubmitAction = vi.fn();
const mockClient = {} as MtgApiClient;

vi.mock('@/api/hooks', () => ({
  useApiClient: () => mockClient,
}));

describe('passing priority during a cast', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mockSubmitAction.mockResolvedValue(undefined);
    useLobbyStore.getState().reset();
    useGameStore.getState().reset();
    useUiStore.getState().cancelCasting();
    useUiStore.getState().exitTargetingMode();
    useLobbyStore.setState({ gameId: 'g1', playerId: 'p1' });
    useGameStore.setState({ submitAction: mockSubmitAction });
  });

  it('drops the cast and its targeting, so no overlay outlives the spell it answers', async () => {
    useUiStore.getState().startCasting({ objectId: SPELL_SNARE, cardName: 'Spell Snare', manaValue: 1, manaCost: ['{U}'] });
    useUiStore.getState().enterTargetingMode({ actionType: LegalActionType.CAST_SPELL, requiredTargets: 1, legalTargets: [] });

    const { result } = renderHook(() => useGameActions());
    await act(() => result.current.passPriority());

    expect(useUiStore.getState().pendingCast).toBeNull();
    expect(useUiStore.getState().targetingMode).toBeNull();
    expect(mockSubmitAction).toHaveBeenCalledWith(mockClient, 'g1', 'p1', { passPriority: {} }, undefined, undefined);
  });
});
