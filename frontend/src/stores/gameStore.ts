import { create } from 'zustand';
import type { MtgApiClient } from '../api/client';
import type { ActionInput } from '../types/actions';
import type { GetGameStateResponse } from '../types/api';
import type { GamePhase } from '../types/enums';
import type { LegalAction, PlayerInfo } from '../types/models';

export const GAME_POLL_INTERVAL_MS = 2000;

export interface GameState {
  gameState: GetGameStateResponse | null;
  legalActions: LegalAction[];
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
  isLoading: false,
  isSubmitting: false,
  error: null,
  pollingInterval: null,
};

function errorMessage(e: unknown, fallback: string): string {
  return e instanceof Error ? e.message : fallback;
}

export const useGameStore = create<GameState & GameActions>()((set, get) => {
  const refresh = async (client: MtgApiClient, gameId: string, playerId: string) => {
    await get().fetchGameState(client, gameId, playerId);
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
        set({ isLoading: false, error: errorMessage(e, 'Failed to fetch game state') });
      }
    },

    fetchLegalActions: async (client, gameId, playerId) => {
      try {
        const res = await client.getLegalActions({ gameId, playerId });
        set({ legalActions: res.actions });
      } catch (e) {
        set({ error: errorMessage(e, 'Failed to fetch legal actions') });
      }
    },

    submitAction: async (client, gameId, playerId, action, holdPriority?) => {
      set({ isSubmitting: true, error: null });
      try {
        await client.submitAction({ gameId, playerId, action, holdPriority });
      } catch (e) {
        set({ isSubmitting: false, error: errorMessage(e, 'Failed to submit action') });
        return;
      }
      set({ isSubmitting: false });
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
