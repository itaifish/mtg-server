import { create } from 'zustand';
import type { MtgApiClient } from '../api/client';
import { forgetPlayerToken } from '../api/playerTokens';
import type { ActionInput } from '../types/actions';
import type { GetGameStateResponse } from '../types/api';
import { GameStatus } from '../types/enums';
import type { GamePhase } from '../types/enums';
import type { LegalAction, PlayerInfo } from '../types/models';
import { useToastStore } from './toastStore';

export const GAME_POLL_INTERVAL_MS = 2000;

export interface GameState {
  gameState: GetGameStateResponse | null;
  legalActions: LegalAction[];
  /**
   * The `actionCount` of the game state the legal actions were fetched
   * after. The two requests are separate, so for a moment after a poll the
   * actions can belong to an older state than `gameState`.
   */
  legalActionsActionCount: number | null;
  isLoading: boolean;
  isSubmitting: boolean;
  error: string | null;
  pollingInterval: number | null;
}

export interface GameActions {
  /** With `playerId`, the fetched state includes that player's hand. */
  fetchGameState: (
    client: MtgApiClient,
    gameId: string,
    playerId?: string,
  ) => Promise<void>;
  fetchLegalActions: (
    client: MtgApiClient,
    gameId: string,
    playerId: string,
  ) => Promise<void>;
  /**
   * Rejects with the server's error when the action fails. The error is also
   * recorded in `error` and shown as a toast, so a caller only needs the
   * rejection to decide what to do next.
   */
  submitAction: (
    client: MtgApiClient,
    gameId: string,
    playerId: string,
    action: ActionInput,
    holdPriority?: boolean,
  ) => Promise<void>;
  startPolling: (
    client: MtgApiClient,
    gameId: string,
    playerId: string,
    intervalMs?: number,
  ) => void;
  stopPolling: () => void;
  reset: () => void;
  clearError: () => void;
}

export const selectCurrentPhase = (state: GameState): GamePhase | undefined =>
  state.gameState?.phase;

/** CR 117: the player with priority is the one who may act now, on any player's turn. */
export const selectHasPriority = (state: GameState, playerId: string): boolean =>
  state.gameState?.priorityPlayerId === playerId;

/** @deprecated The old name of `selectHasPriority`. It never meant "is the active player". */
export const selectIsMyTurn = selectHasPriority;

export const selectMyPlayer = (
  state: GameState,
  playerId: string,
): PlayerInfo | undefined =>
  state.gameState?.players.find((p) => p.playerId === playerId);

export const selectOpponentPlayers = (
  state: GameState,
  playerId: string,
): PlayerInfo[] =>
  state.gameState?.players.filter((p) => p.playerId !== playerId) ?? [];

const initialState: GameState = {
  gameState: null,
  legalActions: [],
  legalActionsActionCount: null,
  isLoading: false,
  isSubmitting: false,
  error: null,
  pollingInterval: null,
};

function errorMessage(e: unknown, fallback: string): string {
  return e instanceof Error ? e.message : fallback;
}

export const useGameStore = create<GameState & GameActions>()((set, get) => {
  const recordError = (message: string, state: Partial<GameState> = {}) => {
    set({ ...state, error: message });
  };

  /**
   * The seat is over when the game finished or the player conceded. Nothing
   * changes for the player after that, so polling stops and the token goes.
   */
  const endSeat = (gameId: string, playerId: string) => {
    get().stopPolling();
    forgetPlayerToken(gameId, playerId);
  };

  const refresh = async (client: MtgApiClient, gameId: string, playerId: string) => {
    await get().fetchGameState(client, gameId, playerId);
    if (get().gameState?.status === GameStatus.FINISHED) {
      endSeat(gameId, playerId);
      return;
    }
    await get().fetchLegalActions(client, gameId, playerId);
  };

  return {
    ...initialState,

    fetchGameState: async (client, gameId, playerId?) => {
      set({ isLoading: true });
      try {
        const gameState = await client.getGameState({ gameId, playerId });
        set({ gameState, isLoading: false });
      } catch (e) {
        recordError(errorMessage(e, 'Failed to fetch game state'), { isLoading: false });
      }
    },

    fetchLegalActions: async (client, gameId, playerId) => {
      const actionCount = get().gameState?.actionCount ?? null;
      try {
        const res = await client.getLegalActions({ gameId, playerId });
        set({ legalActions: res.actions, legalActionsActionCount: actionCount });
      } catch (e) {
        recordError(errorMessage(e, 'Failed to fetch legal actions'));
      }
    },

    submitAction: async (client, gameId, playerId, action, holdPriority?) => {
      set({ isSubmitting: true, error: null });
      try {
        await client.submitAction({ gameId, playerId, action, holdPriority });
      } catch (e) {
        recordError(errorMessage(e, 'Failed to submit action'), { isSubmitting: false });
        throw e;
      }
      set({ isSubmitting: false });
      if ('concede' in action) {
        endSeat(gameId, playerId);
        // The server no longer accepts this player's token, so the public
        // state is read without it.
        await get().fetchGameState(client, gameId);
        return;
      }
      await refresh(client, gameId, playerId);
    },

    startPolling: (client, gameId, playerId, intervalMs = GAME_POLL_INTERVAL_MS) => {
      get().stopPolling();
      // A slow response must not let requests pile up, so a tick is skipped
      // while the previous one is still waiting for the server.
      let inFlight = false;
      const id = window.setInterval(async () => {
        if (inFlight) return;
        inFlight = true;
        try {
          await refresh(client, gameId, playerId);
        } finally {
          inFlight = false;
        }
      }, intervalMs);
      set({ pollingInterval: id });
    },

    stopPolling: () => {
      const { pollingInterval } = get();
      if (pollingInterval !== null) {
        window.clearInterval(pollingInterval);
        set({ pollingInterval: null });
      }
    },

    reset: () => {
      get().stopPolling();
      set(initialState);
    },

    clearError: () => set({ error: null }),
  };
});

// One toast per change of the store's error. Polling can repeat the same
// message, and an already visible toast is not duplicated.
useGameStore.subscribe((state, previous) => {
  if (state.error && state.error !== previous.error) {
    useToastStore.getState().showError(state.error);
  }
});
