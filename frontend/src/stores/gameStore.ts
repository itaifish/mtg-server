import { create } from 'zustand';
import { ApiError } from '../api/client';
import type { MtgApiClient } from '../api/client';
import type { ActionInput } from '../types/actions';
import type { GameLogEntry, GetGameStateResponse, StackEntryInfo } from '../types/api';
import { GameStatus } from '../types/enums';
import type { GamePhase } from '../types/enums';
import type { LegalAction, PlayerInfo } from '../types/models';
import { mergeEventHistory } from '../utils/eventHistory';
import type { EventHistory } from '../utils/eventHistory';
import { nextResolvingSource } from '../utils/resolvingSource';
import { useToastStore } from './toastStore';

export const GAME_POLL_INTERVAL_MS = 2000;

/**
 * How soon the client polls again after a poll found the game moved on. The
 * opponent of a player in the middle of a storm or cascade turn sees each
 * step this quickly, and the poll returns to the normal interval once
 * nothing changes.
 */
export const GAME_FOLLOW_UP_POLL_MS = 400;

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

/**
 * The game as one player sees it. A null `playerId` is the public view, with
 * no hand and no pending decision. Action counts only order the states of one
 * seat: another game or another player can be at the same count.
 */
export interface Seat {
  gameId: string;
  playerId: string | null;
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
  /** The seat `gameState` was fetched for. */
  gameStateSeat: Seat | null;
  /** The seat `legalActions` were fetched for. */
  legalActionsSeat: Seat | null;
  isLoading: boolean;
  isSubmitting: boolean;
  error: string | null;
  pollingInterval: number | null;
  /** Every log entry this client has seen in the game, beyond the latest ones a state carries. */
  eventHistory: EventHistory | null;
  /** The spell or ability whose resolution asks the pending decision, when the client saw it leave the stack. */
  resolvingSource: StackEntryInfo | null;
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

const NO_EVENTS: GameLogEntry[] = [];

/** The log of the game on screen: every entry this client has seen, or the state's latest ones. */
export const selectGameLog = (state: GameState): GameLogEntry[] => {
  const { gameState, eventHistory } = state;
  if (!gameState) return NO_EVENTS;
  return eventHistory?.gameId === gameState.gameId ? eventHistory.entries : gameState.recentEvents ?? NO_EVENTS;
};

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
  gameStateSeat: null,
  legalActionsSeat: null,
  isLoading: false,
  isSubmitting: false,
  error: null,
  pollingInterval: null,
  eventHistory: null,
  resolvingSource: null,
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

function sameSeat(a: Seat | null, b: Seat | null): boolean {
  return a !== null && b !== null && a.gameId === b.gameId && a.playerId === b.playerId;
}

/**
 * Whether the held state may stay on screen while the requested view loads.
 * After a concede the public view replaces the seat's view of the same game.
 * The state of another game or another player must never show.
 */
function canStandIn(held: Seat | null, requested: Seat): boolean {
  return held !== null && held.gameId === requested.gameId &&
    (requested.playerId === null || held.playerId === requested.playerId);
}

export const useGameStore = create<GameState & GameActions>()((set, get) => {
  // Polls and refreshes resolve out of order, so only a response for the seat
  // asked for last may write.
  let latestStateSeat: Seat | null = null;
  let latestActionsSeat: Seat | null = null;
  let followUpPoll: ReturnType<typeof setTimeout> | null = null;

  const cancelFollowUpPoll = () => {
    if (followUpPoll !== null) clearTimeout(followUpPoll);
    followUpPoll = null;
  };

  /** Clears the state and legal actions of any game or player other than `seat`, so nothing of them shows. */
  const clearOtherViews = (seat: Seat) => {
    const { gameStateSeat, legalActionsSeat } = get();
    if (gameStateSeat !== null && !canStandIn(gameStateSeat, seat)) {
      set({ gameState: null, gameStateSeat: null });
    }
    if (legalActionsSeat !== null && !sameSeat(legalActionsSeat, seat)) {
      set({ legalActions: [], legalActionsActionCount: null, legalActionsSeat: null });
    }
  };

  const recordError = (message: string, state: Partial<GameState> = {}) => {
    set({ ...state, error: message });
  };

  const refresh = async (client: MtgApiClient, gameId: string, playerId: string) => {
    await get().fetchGameState(client, gameId, playerId);
    // Polling stops when the game is over. The player token stays: in a match
    // it is the credential for the match and for every later game, and the
    // match panel forgets it once the match is over.
    if (get().gameState?.status === GameStatus.FINISHED) {
      get().stopPolling();
      return;
    }
    await get().fetchLegalActions(client, gameId, playerId);
  };

  return {
    ...initialState,

    fetchGameState: async (client, gameId, playerId?) => {
      const seat: Seat = { gameId, playerId: playerId ?? null };
      latestStateSeat = seat;
      const heldSeat = get().gameStateSeat;
      if (heldSeat !== null && !canStandIn(heldSeat, seat)) set({ gameState: null, gameStateSeat: null });
      set({ isLoading: true });
      try {
        const known = sameSeat(get().gameStateSeat, seat) ? knownActionCount(get().gameState) : undefined;
        const gameState = await client.getGameState({
          gameId,
          playerId,
          ...(known !== undefined ? { knownActionCount: known } : {}),
        });
        const held = get();
        const current = sameSeat(held.gameStateSeat, seat) ? held.gameState : null;
        const isStale = !sameSeat(latestStateSeat, seat) ||
          (current !== null && gameState.actionCount < current.actionCount) ||
          (current === null && gameState.notModified === true);
        if (isStale) {
          set({ isLoading: false });
          return;
        }
        if (current && gameState.notModified) {
          // The server leaves the state body out and only refreshes the
          // clock, which runs between actions.
          const withClock = gameState.clock ? { ...current, clock: gameState.clock } : current;
          set({ gameState: withClock, isLoading: false });
          return;
        }
        set({
          gameState,
          gameStateSeat: seat,
          isLoading: false,
          eventHistory: mergeEventHistory(get().eventHistory, gameId, gameState.recentEvents ?? []),
          resolvingSource: nextResolvingSource(current, gameState, held.resolvingSource),
        });
      } catch (e) {
        recordError(errorMessage(e, 'Failed to fetch game state'), { isLoading: false });
      }
    },

    fetchLegalActions: async (client, gameId, playerId) => {
      const seat: Seat = { gameId, playerId };
      latestActionsSeat = seat;
      if (!sameSeat(get().legalActionsSeat, seat)) {
        set({ legalActions: [], legalActionsActionCount: null, legalActionsSeat: null });
      }
      try {
        const known = get().legalActionsActionCount;
        const res = await client.getLegalActions({
          gameId,
          playerId,
          ...(known !== null ? { knownActionCount: known } : {}),
        });
        if (!sameSeat(latestActionsSeat, seat)) return;
        const { gameState, gameStateSeat, legalActionsActionCount, legalActionsSeat } = get();
        const stateCount = sameSeat(gameStateSeat, seat) ? gameState?.actionCount : undefined;
        const actionsCount = sameSeat(legalActionsSeat, seat) ? legalActionsActionCount : null;
        const seenCounts = [stateCount, actionsCount].filter((count) => count != null);
        if (seenCounts.some((count) => res.actionCount < count)) return;
        // The server leaves the actions and the decision out when they are
        // still the ones this store holds.
        if (res.notModified) return;
        set({ legalActions: res.actions, legalActionsActionCount: res.actionCount, legalActionsSeat: seat });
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
        get().stopPolling();
        // The server no longer accepts this player's token, so the public
        // state is read without it.
        await get().fetchGameState(client, gameId);
        return;
      }
      await refresh(client, gameId, playerId);
    },

    startPolling: (client, gameId, playerId, intervalMs = GAME_POLL_INTERVAL_MS) => {
      get().stopPolling();
      clearOtherViews({ gameId, playerId });
      // A slow response must not let requests pile up, so a tick is skipped
      // while the previous one is still waiting for the server.
      let inFlight = false;
      const poll = async () => {
        if (inFlight) return;
        inFlight = true;
        const before = get().gameState?.actionCount;
        try {
          await refresh(client, gameId, playerId);
        } finally {
          inFlight = false;
        }
        const after = get().gameState?.actionCount;
        if (before !== undefined && after !== before && get().pollingInterval === id) {
          cancelFollowUpPoll();
          followUpPoll = setTimeout(() => {
            followUpPoll = null;
            void poll();
          }, GAME_FOLLOW_UP_POLL_MS);
        }
      };
      const id = window.setInterval(() => void poll(), intervalMs);
      set({ pollingInterval: id });
    },

    startSpectating: (client, gameId, intervalMs = GAME_POLL_INTERVAL_MS) => {
      get().stopPolling();
      clearOtherViews({ gameId, playerId: null });
      latestActionsSeat = null;
      set({ legalActions: [], legalActionsActionCount: null, legalActionsSeat: null });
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
      cancelFollowUpPoll();
      const { pollingInterval } = get();
      if (pollingInterval !== null) {
        window.clearInterval(pollingInterval);
        set({ pollingInterval: null });
      }
    },

    reset: () => {
      get().stopPolling();
      latestStateSeat = null;
      latestActionsSeat = null;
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
