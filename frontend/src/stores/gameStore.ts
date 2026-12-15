import { create } from 'zustand';
import { ApiError } from '../api/client';
import type { MtgApiClient } from '../api/client';
import { forgetPlayerToken } from '../api/playerTokens';
import type { ActionInput } from '../types/actions';
import type { GetGameStateResponse } from '../types/api';
import { GameStatus } from '../types/enums';
import type { GamePhase } from '../types/enums';
import type { LegalAction, PlayerInfo } from '../types/models';
import { useToastStore } from './toastStore';

export const GAME_POLL_INTERVAL_MS = 2000;

/** The server starts the message of a stale `expectedActionCount` rejection with this. */
export const STALE_STATE_MESSAGE_PREFIX = 'stale state';

/**
 * Thrown by `submitAction` when the server refused an action because the game
 * moved past `expectedActionCount`. The store has already refreshed and shows
 * no error for it.
 */
export class StaleStateError extends Error {
  constructor(message: string) {
    super(message);
    this.name = 'StaleStateError';
  }
}

export function isStaleStateRejection(e: unknown): boolean {
  return e instanceof ApiError &&
    e.errorType === 'IllegalActionError' &&
    e.message.startsWith(STALE_STATE_MESSAGE_PREFIX);
}

export interface GameState {
  gameState: GetGameStateResponse | null;
  legalActions: LegalAction[];
  /**
   * The `actionCount` of the game state the server computed the legal
   * actions on. The two requests are separate, so it can differ from
   * `gameState.actionCount` for a moment after a poll.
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
   *
   * With `expectedActionCount`, the server applies the action only to that
   * state. When the game has moved on, the store refreshes and rejects with
   * `StaleStateError` without recording an error.
   */
  submitAction: (
    client: MtgApiClient,
    gameId: string,
    playerId: string,
    action: ActionInput,
    holdPriority?: boolean,
    expectedActionCount?: number,
  ) => Promise<void>;
  startPolling: (
    client: MtgApiClient,
    gameId: string,
    playerId: string,
    intervalMs?: number,
  ) => void;
  /**
   * Polls the public state of a game, as a viewer with no seat. The requests
   * carry no player token, so the server returns no hand and no pending
   * decision. Polling stops once the game has finished.
   */
  startSpectating: (
    client: MtgApiClient,
    gameId: string,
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

const STARTED_STATUSES: ReadonlySet<GameStatus> = new Set([
  GameStatus.IN_PROGRESS,
  GameStatus.FINISHED,
]);

/**
 * The actionCount to send with a poll, or `undefined` when the client has no
 * state yet. Pregame states change without changing actionCount, so a
 * conditional poll only applies after the game has started.
 */
function knownActionCount(state: GetGameStateResponse | null): number | undefined {
  if (!state || !STARTED_STATUSES.has(state.status)) return undefined;
  return state.actionCount;
}

/** Polls and refreshes can resolve out of order, so a response for an older state of the same game is dropped. */
function isOlderThan(
  current: { gameId: string; actionCount: number | null } | null,
  response: { gameId: string; actionCount: number },
): boolean {
  return current !== null &&
    current.gameId === response.gameId &&
    current.actionCount !== null &&
    response.actionCount < current.actionCount;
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
        const gameState = await client.getGameState({
          gameId,
          playerId,
          ...(knownActionCount(get().gameState) !== undefined
            ? { knownActionCount: knownActionCount(get().gameState) }
            : {}),
        });
        if (isOlderThan(get().gameState, gameState)) {
          set({ isLoading: false });
          return;
        }
        if (gameState.notModified) {
          // The server leaves the state body out and only refreshes the
          // clock, which runs between actions.
          const current = get().gameState;
          const withClock = current && gameState.clock
            ? { ...current, clock: gameState.clock }
            : current;
          set({ gameState: withClock, isLoading: false });
          return;
        }
        set({ gameState, isLoading: false });
      } catch (e) {
        recordError(errorMessage(e, 'Failed to fetch game state'), { isLoading: false });
      }
    },

    fetchLegalActions: async (client, gameId, playerId) => {
      try {
        const known = get().legalActionsActionCount;
        const res = await client.getLegalActions({
          gameId,
          playerId,
          ...(known !== null ? { knownActionCount: known } : {}),
        });
        const { gameState, legalActionsActionCount } = get();
        const newestSeen = gameState && {
          gameId: gameState.gameId,
          actionCount: Math.max(gameState.actionCount, legalActionsActionCount ?? gameState.actionCount),
        };
        if (isOlderThan(newestSeen, res)) return;
        // The server leaves the actions and the decision out when they are
        // still the ones this store holds.
        if (res.notModified) return;
        set({ legalActions: res.actions, legalActionsActionCount: res.actionCount });
      } catch (e) {
        recordError(errorMessage(e, 'Failed to fetch legal actions'));
      }
    },

    submitAction: async (client, gameId, playerId, action, holdPriority?, expectedActionCount?) => {
      set({ isSubmitting: true, error: null });
      try {
        await client.submitAction({ gameId, playerId, action, holdPriority, expectedActionCount });
      } catch (e) {
        if (isStaleStateRejection(e)) {
          set({ isSubmitting: false });
          await refresh(client, gameId, playerId);
          throw new StaleStateError(errorMessage(e, STALE_STATE_MESSAGE_PREFIX));
        }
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

    startSpectating: (client, gameId, intervalMs = GAME_POLL_INTERVAL_MS) => {
      get().stopPolling();
      set({ legalActions: [], legalActionsActionCount: null });
      let inFlight = false;
      const watch = async () => {
        if (inFlight) return;
        inFlight = true;
        try {
          await get().fetchGameState(client, gameId);
          if (get().gameState?.status === GameStatus.FINISHED) get().stopPolling();
        } finally {
          inFlight = false;
        }
      };
      const id = window.setInterval(watch, intervalMs);
      set({ pollingInterval: id });
      void watch();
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
