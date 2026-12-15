import { describe, it, expect, vi, beforeEach } from 'vitest';
import { renderHook, act } from '@testing-library/react';
import { useGameActions } from '../useGameActions';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import type { MtgApiClient } from '@/api/client';
import { StaleStateError } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';
import { useToastStore } from '@/stores/toastStore';
import { GAME_CHANGED_NOTICE } from '../useGameActions';

// Mock the API client context
const mockSubmitAction = vi.fn();
const mockClient: MtgApiClient = {
  ping: vi.fn(),
  createGame: vi.fn(),
  joinGame: vi.fn(),
  setReady: vi.fn(),
  getGameState: vi.fn(),
  submitAction: vi.fn(),
  getLegalActions: vi.fn(),
} as unknown as MtgApiClient;

vi.mock('@/api/hooks', () => ({
  useApiClient: () => mockClient,
}));

function setupStores(gameId: string, playerId: string) {
  useLobbyStore.setState({ gameId, playerId });
  useGameStore.setState({ submitAction: mockSubmitAction });
}

describe('useGameActions', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mockSubmitAction.mockResolvedValue(undefined);
    useLobbyStore.getState().reset();
    useGameStore.getState().reset();
    setupStores('g1', 'p1');
  });

  it('passPriority submits correct action', async () => {
    const { result } = renderHook(() => useGameActions());
    await act(() => result.current.passPriority());
    expect(mockSubmitAction).toHaveBeenCalledWith(mockClient, 'g1', 'p1', { passPriority: {} }, undefined, undefined);
  });

  it('playLand submits correct action', async () => {
    const { result } = renderHook(() => useGameActions());
    await act(() => result.current.playLand(42));
    expect(mockSubmitAction).toHaveBeenCalledWith(mockClient, 'g1', 'p1', { playLand: { objectId: 42 } }, undefined, undefined);
  });

  it('castSpell submits correct action', async () => {
    const { result } = renderHook(() => useGameActions());
    await act(() => result.current.castSpell(10, [{ paidWith: ['WHITE'] }]));
    expect(mockSubmitAction).toHaveBeenCalledWith(mockClient, 'g1', 'p1', {
      castSpell: { objectId: 10, manaPayment: [{ paidWith: ['WHITE'] }], targets: undefined, modeChoices: undefined },
    }, undefined, undefined);
  });

  it('activateManaAbility submits correct action', async () => {
    const { result } = renderHook(() => useGameActions());
    await act(() => result.current.activateManaAbility(5, 0));
    expect(mockSubmitAction).toHaveBeenCalledWith(mockClient, 'g1', 'p1', {
      activateManaAbility: { objectId: 5, abilityIndex: 0 },
    }, undefined, undefined);
  });

  it('declareAttackers submits correct action', async () => {
    const { result } = renderHook(() => useGameActions());
    await act(() => result.current.declareAttackers([{ objectId: 1, targetPlayerId: 'p2' }]));
    expect(mockSubmitAction).toHaveBeenCalledWith(mockClient, 'g1', 'p1', {
      declareAttackers: { attackers: [{ objectId: 1, targetPlayerId: 'p2' }] },
    }, undefined, undefined);
  });

  it('declareBlockers submits correct action', async () => {
    const { result } = renderHook(() => useGameActions());
    await act(() => result.current.declareBlockers([{ objectId: 2, blockingId: 1 }]));
    expect(mockSubmitAction).toHaveBeenCalledWith(mockClient, 'g1', 'p1', {
      declareBlockers: { blockers: [{ objectId: 2, blockingId: 1 }] },
    }, undefined, undefined);
  });

  it('chooseFirstPlayer submits correct action', async () => {
    const { result } = renderHook(() => useGameActions());
    await act(() => result.current.chooseFirstPlayer('p2'));
    expect(mockSubmitAction).toHaveBeenCalledWith(mockClient, 'g1', 'p1', {
      chooseFirstPlayer: { firstPlayerId: 'p2' },
    }, undefined, undefined);
  });

  it('keepHand submits correct action', async () => {
    const { result } = renderHook(() => useGameActions());
    await act(() => result.current.keepHand([3, 4]));
    expect(mockSubmitAction).toHaveBeenCalledWith(mockClient, 'g1', 'p1', {
      keepHand: { cardsToBottom: [3, 4] },
    }, undefined, undefined);
  });

  it('keepHand without cardsToBottom', async () => {
    const { result } = renderHook(() => useGameActions());
    await act(() => result.current.keepHand());
    expect(mockSubmitAction).toHaveBeenCalledWith(mockClient, 'g1', 'p1', {
      keepHand: { cardsToBottom: undefined },
    }, undefined, undefined);
  });

  it('mulligan submits correct action', async () => {
    const { result } = renderHook(() => useGameActions());
    await act(() => result.current.mulligan());
    expect(mockSubmitAction).toHaveBeenCalledWith(mockClient, 'g1', 'p1', { mulligan: {} }, undefined, undefined);
  });

  it('concede submits correct action', async () => {
    const { result } = renderHook(() => useGameActions());
    await act(() => result.current.concede());
    expect(mockSubmitAction).toHaveBeenCalledWith(mockClient, 'g1', 'p1', { concede: {} }, undefined, undefined);
  });

  it('sets error on failure', async () => {
    mockSubmitAction.mockRejectedValueOnce(new Error('Server error'));
    const { result } = renderHook(() => useGameActions());
    await act(() => result.current.passPriority());
    expect(result.current.error).toBe('Server error');
  });

  it('sets fallback error for non-Error throws', async () => {
    mockSubmitAction.mockRejectedValueOnce('unknown');
    const { result } = renderHook(() => useGameActions());
    await act(() => result.current.passPriority());
    expect(result.current.error).toBe('Action failed');
  });

  it('does nothing when gameId is null', async () => {
    useLobbyStore.setState({ gameId: null });
    const { result } = renderHook(() => useGameActions());
    await act(() => result.current.passPriority());
    expect(mockSubmitAction).not.toHaveBeenCalled();
  });

  it('does nothing when playerId is null', async () => {
    useLobbyStore.setState({ playerId: null });
    const { result } = renderHook(() => useGameActions());
    await act(() => result.current.passPriority());
    expect(mockSubmitAction).not.toHaveBeenCalled();
  });
});

describe('useGameActions state guard', () => {
  const stateAt = (actionCount: number) => ({ gameId: 'g1', actionCount, players: [] }) as unknown as import('@/types/api').GetGameStateResponse;

  beforeEach(() => {
    vi.clearAllMocks();
    mockSubmitAction.mockResolvedValue(undefined);
    useLobbyStore.getState().reset();
    useGameStore.getState().reset();
    useGameStore.setState({ submitAction: mockSubmitAction, gameState: stateAt(7) });
    useLobbyStore.setState({ gameId: 'g1', playerId: 'p1' });
    useUiStore.getState().reset();
    useUiStore.getState().reset();
    useToastStore.getState().clear();
  });

  it('sends the action count of the state the player is looking at with every manual action', async () => {
    const { result } = renderHook(() => useGameActions());
    await act(() => result.current.passPriority());
    await act(() => result.current.playLand(3));
    await act(() => result.current.castSpell(4, []));
    await act(() => result.current.activateManaAbility(5, 0));
    await act(() => result.current.activateAbility(5, 1, [], []));
    await act(() => result.current.declareAttackers([{ objectId: 1, targetPlayerId: 'p2' }]));
    await act(() => result.current.declareBlockers([{ objectId: 2, blockingId: 1 }]));
    await act(() => result.current.answerDecision({ yesNo: { value: true } }));
    await act(() => result.current.keepHand([3]));
    await act(() => result.current.mulligan());
    await act(() => result.current.chooseFirstPlayer('p2'));
    await act(() => result.current.setAutoPass('UNTIL_PHASE', 'END' as never));

    expect(mockSubmitAction).toHaveBeenCalledTimes(12);
    for (const call of mockSubmitAction.mock.calls) {
      expect(call[5]).toBe(7);
    }
  });

  it('sends no count for concede, because it may follow any state', async () => {
    const { result } = renderHook(() => useGameActions());
    await act(() => result.current.concede());
    expect(mockSubmitAction).toHaveBeenCalledWith(mockClient, 'g1', 'p1', { concede: {} }, undefined, undefined);
  });

  it('shows a gentle notice and drops the in-progress cast on a stale rejection', async () => {
    mockSubmitAction.mockRejectedValueOnce(new StaleStateError('stale state: the game moved on'));
    useUiStore.setState({
      pendingCast: { objectId: 4, cardName: 'Lightning Bolt', manaValue: 1 },
      targetingMode: { actionType: 'CAST_SPELL' as never, requiredTargets: 1, selectedTargets: [] },
    });
    const { result } = renderHook(() => useGameActions());

    await act(() => result.current.castSpell(4, []));

    expect(result.current.error).toBeNull();
    expect(useToastStore.getState().toasts).toEqual([
      { id: expect.any(Number), message: GAME_CHANGED_NOTICE, kind: 'notice' },
    ]);
    expect(useUiStore.getState().pendingCast).toBeNull();
    expect(useUiStore.getState().targetingMode).toBeNull();
  });
});
