import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import {
  GAME_POLL_INTERVAL_MS,
  selectHasPriority,
  selectIsMyTurn,
  useGameStore,
} from '../gameStore';
import type { MtgApiClient } from '../../api/client';
import type { GetGameStateResponse, GetLegalActionsResponse } from '../../types/api';
import { GamePhase, GameStatus, LegalActionType } from '../../types/enums';
import { createPassPriority } from '../../types/actions';

const gameState: GetGameStateResponse = {
  gameId: 'g1',
  status: GameStatus.IN_PROGRESS,
  players: [],
  turnNumber: 2,
  actionCount: 5,
  phase: GamePhase.UPKEEP,
  priorityPlayerId: 'p2',
  activePlayerId: 'p1',
};

const legalActions: GetLegalActionsResponse = { gameId: 'g1', actionCount: 5, actions: [] };

function mockClient(overrides: Partial<MtgApiClient> = {}): MtgApiClient {
  return {
    getGameState: vi.fn().mockResolvedValue(gameState),
    getLegalActions: vi.fn().mockResolvedValue(legalActions),
    submitAction: vi.fn().mockResolvedValue({ gameId: 'g1', actionCount: 6, status: GameStatus.IN_PROGRESS }),
    ...overrides,
  } as unknown as MtgApiClient;
}

/** Lets promise callbacks that are already queued run. */
async function flushPromises(): Promise<void> {
  for (let i = 0; i < 10; i++) {
    await Promise.resolve();
  }
}

describe('gameStore refresh', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    useGameStore.getState().reset();
  });

  afterEach(() => {
    useGameStore.getState().reset();
    vi.useRealTimers();
  });

  describe('fetchLegalActions', () => {
    it('keeps the abilityIndex the server sent', async () => {
      const actions = [
        { actionType: LegalActionType.ACTIVATE_MANA_ABILITY, objectId: 7, abilityIndex: 1 },
        { actionType: LegalActionType.ACTIVATE_MANA_ABILITY, objectId: 8, abilityIndex: 0 },
        { actionType: LegalActionType.ACTIVATE_MANA_ABILITY, objectId: 8, abilityIndex: 2 },
      ];
      const client = mockClient({
        getLegalActions: vi.fn().mockResolvedValue({ gameId: 'g1', actions }),
      });

      await useGameStore.getState().fetchLegalActions(client, 'g1', 'p1');

      expect(useGameStore.getState().legalActions.map((a) => a.abilityIndex)).toEqual([1, 0, 2]);
    });
  });

  describe('fetchGameState', () => {
    it('asks for the state as the given player', async () => {
      const client = mockClient();

      await useGameStore.getState().fetchGameState(client, 'g1', 'p1');
      await useGameStore.getState().fetchGameState(client, 'g1', 'p1');
      await useGameStore.getState().fetchGameState(client, 'g1');

      expect(client.getGameState).toHaveBeenNthCalledWith(1, { gameId: 'g1', playerId: 'p1' });
      expect(client.getGameState).toHaveBeenNthCalledWith(2, {
        gameId: 'g1',
        playerId: 'p1',
        knownActionCount: 5,
      });
      // The player's view holds a hand, so it cannot answer for the public view.
      expect(client.getGameState).toHaveBeenNthCalledWith(3, { gameId: 'g1', playerId: undefined });
    });
  });

  describe('submitAction', () => {
    it('refreshes the game state and the legal actions once each', async () => {
      const client = mockClient();

      await useGameStore.getState().submitAction(client, 'g1', 'p1', createPassPriority());

      expect(client.getGameState).toHaveBeenCalledTimes(1);
      expect(client.getGameState).toHaveBeenCalledWith({ gameId: 'g1', playerId: 'p1' });
      expect(client.getLegalActions).toHaveBeenCalledTimes(1);
      expect(client.getLegalActions).toHaveBeenCalledWith({ gameId: 'g1', playerId: 'p1' });
      expect(useGameStore.getState().gameState).toEqual(gameState);
    });

    it('does not refresh when the server rejects the action', async () => {
      const client = mockClient({
        submitAction: vi.fn().mockRejectedValue(new Error('Illegal action')),
      });

      await expect(
        useGameStore.getState().submitAction(client, 'g1', 'p1', createPassPriority()),
      ).rejects.toThrow('Illegal action');

      expect(client.getGameState).not.toHaveBeenCalled();
      expect(client.getLegalActions).not.toHaveBeenCalled();
      expect(useGameStore.getState().error).toBe('Illegal action');
    });

    it('reports a failed refresh as a fetch error and not as a failed action', async () => {
      const client = mockClient({
        getGameState: vi.fn().mockRejectedValue(undefined),
      });

      await useGameStore.getState().submitAction(client, 'g1', 'p1', createPassPriority());

      expect(useGameStore.getState().isSubmitting).toBe(false);
      expect(useGameStore.getState().error).toBe('Failed to fetch game state');
    });
  });

  describe('polling', () => {
    it('uses the default interval when none is given', async () => {
      const client = mockClient();
      useGameStore.getState().startPolling(client, 'g1', 'p1');

      vi.advanceTimersByTime(GAME_POLL_INTERVAL_MS - 1);
      await flushPromises();
      expect(client.getGameState).not.toHaveBeenCalled();

      vi.advanceTimersByTime(1);
      await flushPromises();
      expect(client.getGameState).toHaveBeenCalledTimes(1);
    });

    it('skips ticks while the previous request is still waiting', async () => {
      let respond: (state: GetGameStateResponse) => void = () => {};
      const slowGetGameState = vi.fn(
        () => new Promise<GetGameStateResponse>((resolve) => { respond = resolve; }),
      );
      const client = mockClient({ getGameState: slowGetGameState });
      useGameStore.getState().startPolling(client, 'g1', 'p1', 1000);

      vi.advanceTimersByTime(3000);
      await flushPromises();
      expect(slowGetGameState).toHaveBeenCalledTimes(1);
      expect(client.getLegalActions).not.toHaveBeenCalled();

      respond(gameState);
      await flushPromises();
      expect(client.getLegalActions).toHaveBeenCalledTimes(1);

      vi.advanceTimersByTime(1000);
      await flushPromises();
      expect(slowGetGameState).toHaveBeenCalledTimes(2);
    });

    it('polls again after a request fails', async () => {
      const getGameState = vi.fn()
        .mockRejectedValueOnce(new Error('offline'))
        .mockResolvedValue(gameState);
      const client = mockClient({ getGameState });
      useGameStore.getState().startPolling(client, 'g1', 'p1', 1000);

      vi.advanceTimersByTime(1000);
      await flushPromises();
      expect(useGameStore.getState().error).toBe('offline');

      vi.advanceTimersByTime(1000);
      await flushPromises();
      expect(getGameState).toHaveBeenCalledTimes(2);
      expect(useGameStore.getState().gameState).toEqual(gameState);
    });
  });

  describe('selectHasPriority', () => {
    const withState = { ...useGameStore.getState(), gameState };

    it('is true for the player with priority, on any player\'s turn', () => {
      expect(selectHasPriority(withState, 'p2')).toBe(true);
    });

    it('is false for the active player who does not have priority', () => {
      expect(selectHasPriority(withState, 'p1')).toBe(false);
    });

    it('is false before the game state loads', () => {
      expect(selectHasPriority({ ...withState, gameState: null }, 'p1')).toBe(false);
    });

    it('is what the deprecated selectIsMyTurn name points at', () => {
      expect(selectIsMyTurn).toBe(selectHasPriority);
    });
  });
});
