import { create } from 'zustand';
import { ApiError } from '../api/client';
import type { ApiErrorType, MtgApiClient } from '../api/client';
import {
  activeSeatFor,
  forgetAllPlayerTokens,
  forgetPlayerToken,
  markActiveSeat,
  playerTokenFor,
  rememberedSeats,
  rememberPlayerToken,
} from '../api/playerTokens';
import type { Seat } from '../api/playerTokens';
import { GameStatus, MatchStatus } from '../types/enums';
import type { GameFormat, MatchLength, TimeBank } from '../types/enums';
import type { BotOpponentDeck, GetGameStateResponse, MatchView } from '../types/api';
import type { DecklistEntry } from '../types/models';

export const SEAT_GONE_MESSAGE =
  'A saved game could not be resumed because it no longer exists or no longer accepts your seat. It was removed from this browser.';
export const GAME_FINISHED_MESSAGE = 'That game has finished, so it was removed from your saved games.';
export const SEAT_CHECK_FAILED_MESSAGE = 'Could not reach the server to resume the game. Try again.';

/** The server answers these when the game is gone or the token no longer holds the seat. */
const SEAT_GONE_ERRORS: ReadonlySet<ApiErrorType> = new Set<ApiErrorType>(['NotFoundError', 'UnauthorizedError']);

/** GetMatch answers this for a game that is not part of a match. */
const STANDALONE_GAME_ERROR: ApiErrorType = 'NotFoundError';

/** A seat saved in this browser that the server still accepts. */
export interface SavedGame {
  gameId: string;
  playerId: string;
  playerName: string;
  opponentNames: string[];
  status: GameStatus;
  turnNumber: number;
}

type SeatCheck =
  | { kind: 'live'; game: SavedGame }
  | { kind: 'finished' }
  | { kind: 'gone' }
  | { kind: 'unreachable' };

const NOTICE_BY_FAILED_CHECK = {
  finished: GAME_FINISHED_MESSAGE,
  gone: SEAT_GONE_MESSAGE,
  unreachable: SEAT_CHECK_FAILED_MESSAGE,
} as const satisfies Record<Exclude<SeatCheck['kind'], 'live'>, string>;

function savedGameOf(seat: Seat, state: GetGameStateResponse): SavedGame | null {
  const me = state.players.find((player) => player.playerId === seat.playerId);
  if (!me) return null;
  return {
    gameId: seat.gameId,
    playerId: seat.playerId,
    playerName: me.name,
    opponentNames: state.players.filter((player) => player.playerId !== seat.playerId).map((player) => player.name),
    status: state.status,
    turnNumber: state.turnNumber,
  };
}

/** Fetches the seat's state with its token. A seat the server no longer knows is forgotten. */
async function checkSeat(client: MtgApiClient, seat: Seat): Promise<SeatCheck> {
  let state: GetGameStateResponse;
  try {
    state = await client.getGameState({ gameId: seat.gameId, playerId: seat.playerId });
  } catch (e) {
    if (e instanceof ApiError && SEAT_GONE_ERRORS.has(e.errorType)) {
      forgetPlayerToken(seat.gameId, seat.playerId);
      return { kind: 'gone' };
    }
    return { kind: 'unreachable' };
  }
  if (state.status === GameStatus.FINISHED) return checkFinishedSeat(client, seat, state);
  return liveSeat(seat, state);
}

function liveSeat(seat: Seat, state: GetGameStateResponse): SeatCheck {
  const game = savedGameOf(seat, state);
  if (!game) {
    forgetPlayerToken(seat.gameId, seat.playerId);
    return { kind: 'gone' };
  }
  return { kind: 'live', game };
}

/**
 * Every game of a match takes the same player token, so a finished game keeps
 * the seat while its match runs. Once the next game exists, the seat moves to it.
 */
async function checkFinishedSeat(client: MtgApiClient, seat: Seat, state: GetGameStateResponse): Promise<SeatCheck> {
  let match: MatchView;
  try {
    ({ match } = await client.getMatch(seat.gameId, seat.playerId));
  } catch (e) {
    if (!(e instanceof ApiError)) return { kind: 'unreachable' };
    if (e.errorType === STANDALONE_GAME_ERROR) {
      forgetPlayerToken(seat.gameId, seat.playerId);
      return { kind: 'finished' };
    }
    if (SEAT_GONE_ERRORS.has(e.errorType)) {
      forgetPlayerToken(seat.gameId, seat.playerId);
      return { kind: 'gone' };
    }
    return { kind: 'unreachable' };
  }
  if (match.status === MatchStatus.FINISHED) {
    for (const game of match.games) forgetPlayerToken(game.gameId, seat.playerId);
    return { kind: 'finished' };
  }
  if (match.currentGameId === seat.gameId) return liveSeat(seat, state);
  const token = playerTokenFor(seat.gameId, seat.playerId);
  if (token && !playerTokenFor(match.currentGameId, seat.playerId)) {
    rememberPlayerToken(match.currentGameId, seat.playerId, token);
  }
  return checkSeat(client, { gameId: match.currentGameId, playerId: seat.playerId });
}

function sameSavedGame(a: SavedGame, b: SavedGame): boolean {
  return a.gameId === b.gameId && a.playerId === b.playerId;
}

export interface GameSummary {
  gameId: string;
  name: string;
  format: GameFormat;
  playerCount: number;
  status: GameStatus;
}

/** What the player brought to the current game, kept so a rematch can repeat it. */
export interface GameSetup {
  format: GameFormat;
  gameName: string;
  decklist: DecklistEntry[];
  sideboard: DecklistEntry[];
  timeBank?: TimeBank;
  /** Set when the opponent was the trained bot, so a rematch seats it again. */
  botOpponent?: BotOpponentDeck;
}

/** The server-side pairing a waiting rematch lobby belongs to. */
export interface RematchContext {
  /** The game the server keys the pairing by. */
  gameId: string;
  /** The game whose result screen started the rematch. */
  finishedGameId: string;
  /**
   * This player's id in the finished game. The server issues a new id for
   * each game a player joins, and it accepts a rematch request only with the
   * id and the token of the finished game.
   */
  finishedPlayerId: string;
  /** The lobby this browser holds a seat in. */
  lobbyGameId: string;
}

/** Why pressing Rematch on a result screen did not start a game. */
export interface RematchNotice {
  /** The finished game whose result screen shows the text. */
  gameId: string;
  text: string;
}

export interface LobbyState {
  gameId: string | null;
  playerId: string | null;
  playerName: string;
  games: GameSummary[];
  isCreating: boolean;
  isJoining: boolean;
  error: string | null;
  /** `null` after a page reload, and for a joined game the lobby list did not show. */
  lastSetup: GameSetup | null;
  /** The in-progress games this browser holds a seat in, as the server last confirmed them. */
  savedGames: SavedGame[];
  /** Why a saved game left the list, shown once on the lobby home. */
  notice: string | null;
  /** Set while this browser waits in a lobby that came from a rematch. */
  rematchContext: RematchContext | null;
  /**
   * A rematch attempt moves the store to the new lobby and back, and the
   * game page takes the result screen down for that time. The button that
   * comes back with the result screen reads the text from here.
   */
  rematchNotice: RematchNotice | null;
  /**
   * The finished game whose Rematch button is waiting for the server. The
   * game page shows a spinner for that game only, because the store names
   * another game for the length of the attempt.
   */
  rematchPendingFor: string | null;
}

export interface LobbyActions {
  fetchGames: (client: MtgApiClient, params?: { search?: string; status?: GameStatus; limit?: number; offset?: number }) => Promise<void>;
  createGame: (
    client: MtgApiClient,
    format: GameFormat,
    gameName: string,
    playerName: string,
    decklist: DecklistEntry[],
    sideboard?: DecklistEntry[],
    timeBank?: TimeBank,
    matchLength?: MatchLength,
    botOpponent?: BotOpponentDeck,
  ) => Promise<string | null>;
  joinGame: (
    client: MtgApiClient,
    gameId: string,
    playerName: string,
    decklist: DecklistEntry[],
    sideboard?: DecklistEntry[],
  ) => Promise<void>;
  leaveGame: (client: MtgApiClient) => Promise<void>;
  setReady: (client: MtgApiClient, ready: boolean) => Promise<void>;
  /**
   * Takes back a seat this browser still holds a token for, after a page
   * reload emptied the store. With `gameId`, the seat this tab played in that
   * game, or the only saved seat in it. Without it, the seat when the browser
   * holds exactly one. Returns whether a seat was taken.
   */
  restoreSeat: (gameId?: string) => boolean;
  /** Lists the saved seats the server still accepts and forgets the rest. */
  loadSavedGames: (client: MtgApiClient) => Promise<void>;
  /**
   * Checks the seat with the server and takes it. Returns the game's status,
   * or `null` when the seat could not be taken; `notice` then says why.
   */
  resumeGame: (client: MtgApiClient, seat: Seat) => Promise<GameStatus | null>;
  /** Removes every saved seat from this browser. */
  forgetSavedGames: () => void;
  clearNotice: () => void;
  /**
   * The rematch lobby the server holds for `gameId`, while it waits.
   * `playerId` is the asking player's id in that finished game.
   */
  readRematchLobby: (client: MtgApiClient, gameId: string, playerId: string) => Promise<string | null>;
  /**
   * Moves this player into `recorded`, the lobby the server answered an offer
   * or a read with. Returns the lobby the player sits in afterwards.
   */
  followRematchLobby: (client: MtgApiClient, context: RematchContext, recorded?: string | null) => Promise<string>;
  /**
   * Ends the rematch pairing: the lobby started its game, or the player left
   * it. The token of the finished game has no use after that and is forgotten.
   */
  endRematch: () => void;
  /**
   * Puts this browser back in `seat` after a rematch attempt failed part way,
   * and leaves the lobby the attempt opened. The result screen of the
   * finished game then stays on screen with its Rematch button.
   */
  returnToSeat: (client: MtgApiClient, seat: Seat) => Promise<void>;
  /** On a lobby poll, moves a player waiting alone into the recorded lobby. */
  yieldRematch: (client: MtgApiClient) => Promise<string | null>;
  setRematchNotice: (notice: RematchNotice | null) => void;
  setRematchPendingFor: (gameId: string | null) => void;
  setPlayerName: (name: string) => void;
  reset: () => void;
  clearError: () => void;
}

const initialState: LobbyState = {
  gameId: null,
  playerId: null,
  playerName: '',
  games: [],
  isCreating: false,
  isJoining: false,
  error: null,
  lastSetup: null,
  savedGames: [],
  notice: null,
  rematchContext: null,
  rematchNotice: null,
  rematchPendingFor: null,
};

function forgetFinishedSeat(context: RematchContext | null): void {
  if (context) forgetPlayerToken(context.finishedGameId, context.finishedPlayerId);
}

export const useLobbyStore = create<LobbyState & LobbyActions>()((set, get) => {
  /** Gives up the seat in the current lobby. The caller keeps or ends the rematch pairing. */
  const leaveSeat = async (client: MtgApiClient): Promise<boolean> => {
    const { gameId, playerId } = get();
    if (!gameId || !playerId) return false;
    try {
      await client.leaveGame({ gameId, playerId });
      set({ gameId: null, playerId: null });
      return true;
    } catch (e) {
      set({ error: e instanceof Error ? e.message : 'Failed to leave game' });
      return false;
    }
  };

  /** Leaves the lobby this player waits in and joins `recorded` with the same deck. False when the player stays. */
  const moveToLobby = async (client: MtgApiClient, context: RematchContext, recorded: string): Promise<boolean> => {
    const { playerName, lastSetup } = get();
    if (!lastSetup) return false;
    if (!(await leaveSeat(client))) {
      set({ error: null, rematchContext: context });
      return false;
    }
    await get().joinGame(client, recorded, playerName, lastSetup.decklist, lastSetup.sideboard);
    const { error } = get();
    if (error !== null) {
      set({ error: null });
      throw new Error(error);
    }
    set({ rematchContext: { ...context, lobbyGameId: recorded } });
    return true;
  };

  return {
  ...initialState,

  fetchGames: async (client, params) => {
    try {
      const res = await client.listGames(params);
      set({ games: res.games });
      // A player waiting alone in a rematch lobby asks the server whether
      // the opponent has offered a lobby since the last poll.
      void get().yieldRematch(client);
    } catch {
      // The lobby polls this list, so the next poll retries.
    }
  },

  createGame: async (
    client,
    format,
    gameName,
    playerName,
    decklist,
    sideboard = [],
    timeBank,
    matchLength,
    botOpponent,
  ) => {
    set({ isCreating: true, error: null });
    try {
      const res = await client.createGame({
        format,
        gameName,
        playerName,
        decklist,
        sideboard,
        timeBank,
        matchLength,
        ...(botOpponent && { botOpponent }),
      });
      set({
        gameId: res.gameId,
        playerId: res.playerId,
        playerName,
        isCreating: false,
        lastSetup: { format, gameName, decklist, sideboard, timeBank, ...(botOpponent && { botOpponent }) },
        rematchContext: null,
      });
      return res.gameId;
    } catch (e) {
      set({ isCreating: false, error: e instanceof Error ? e.message : 'Failed to create game' });
      return null;
    }
  },

  joinGame: async (client, gameId, playerName, decklist, sideboard = []) => {
    set({ isJoining: true, error: null });
    try {
      const res = await client.joinGame({ gameId, playerName, decklist, sideboard });
      const listed = get().games.find((game) => game.gameId === gameId);
      const previous = get().lastSetup;
      set({
        gameId,
        playerId: res.playerId,
        playerName,
        isJoining: false,
        // A lobby reached from a rematch or an invite link can be missing
        // from the polled list. The setup of the last game then stands, with
        // the deck this join brought. A person sits in the other seat of a
        // joined lobby, so the bot of the last game is dropped.
        lastSetup: listed
          ? { format: listed.format, gameName: listed.name, decklist, sideboard }
          : previous && { ...previous, botOpponent: undefined, decklist, sideboard },
        rematchContext: null,
      });
    } catch (e) {
      set({ isJoining: false, error: e instanceof Error ? e.message : 'Failed to join game' });
    }
  },

  leaveGame: async (client) => {
    if (await leaveSeat(client)) get().endRematch();
  },

  setReady: async (client, ready) => {
    const { gameId, playerId } = get();
    if (!gameId || !playerId) return;
    try {
      await client.setReady({ gameId, playerId, ready });
    } catch (e) {
      set({ error: e instanceof Error ? e.message : 'Failed to set ready' });
    }
  },

  restoreSeat: (gameId) => {
    const tabSeat = gameId === undefined ? undefined : activeSeatFor(gameId);
    const seats = tabSeat ? [tabSeat] : rememberedSeats(gameId);
    const seat = seats.length === 1 ? seats[0] : undefined;
    if (!seat) return false;
    get().endRematch();
    markActiveSeat(seat.gameId, seat.playerId);
    set({ gameId: seat.gameId, playerId: seat.playerId });
    return true;
  },

  loadSavedGames: async (client) => {
    const checks = await Promise.all(rememberedSeats().map((seat) => checkSeat(client, seat)));
    // Seats in two games of one match can both lead to the current game.
    const savedGames = checks
      .flatMap((check) => (check.kind === 'live' ? [check.game] : []))
      .filter((game, index, all) => all.findIndex((other) => sameSavedGame(other, game)) === index);
    const lostSeat = checks.some((check) => check.kind === 'gone');
    set((state) => ({ savedGames, notice: lostSeat ? SEAT_GONE_MESSAGE : state.notice }));
  },

  resumeGame: async (client, seat) => {
    const check = await checkSeat(client, seat);
    if (check.kind === 'live') {
      const { gameId, playerId, playerName } = check.game;
      markActiveSeat(gameId, playerId);
      set({ gameId, playerId, playerName, notice: null });
      return check.game.status;
    }
    const notice = NOTICE_BY_FAILED_CHECK[check.kind];
    set((state) => ({
      notice,
      savedGames: check.kind === 'unreachable'
        ? state.savedGames
        : state.savedGames.filter((game) => game.gameId !== seat.gameId || game.playerId !== seat.playerId),
    }));
    return null;
  },

  forgetSavedGames: () => {
    forgetAllPlayerTokens();
    set({ savedGames: [], notice: null });
  },

  clearNotice: () => set({ notice: null }),

  readRematchLobby: async (client, gameId, playerId) => {
    const res = await client.offerRematch({ gameId, playerId });
    return res.rematchGameId ?? null;
  },

  followRematchLobby: async (client, context, recorded = null) => {
    if (recorded === null || recorded === context.lobbyGameId) {
      set({ rematchContext: context });
      return context.lobbyGameId;
    }
    return (await moveToLobby(client, context, recorded)) ? recorded : context.lobbyGameId;
  },

  yieldRematch: async (client) => {
    const { rematchContext, playerId, gameId } = get();
    if (!rematchContext || !playerId || gameId !== rematchContext.lobbyGameId) return null;
    try {
      const state = await client.getGameState({ gameId: rematchContext.lobbyGameId, playerId });
      if (state.players.length > 1) return null;
      const recorded = await get().readRematchLobby(client, rematchContext.gameId, rematchContext.finishedPlayerId);
      if (recorded === null || recorded === rematchContext.lobbyGameId) return null;
      return (await moveToLobby(client, rematchContext, recorded)) ? recorded : null;
    } catch {
      // The next lobby poll tries again.
      return null;
    }
  },

  endRematch: () => {
    forgetFinishedSeat(get().rematchContext);
    set({ rematchContext: null });
  },

  returnToSeat: async (client, seat) => {
    const { gameId, playerId } = get();
    if (gameId && playerId && gameId !== seat.gameId) {
      await client.leaveGame({ gameId, playerId }).catch(() => undefined);
    }
    set({ gameId: seat.gameId, playerId: seat.playerId, rematchContext: null, error: null });
  },

  setRematchNotice: (notice) => set({ rematchNotice: notice }),
  setRematchPendingFor: (gameId) => set({ rematchPendingFor: gameId }),

  setPlayerName: (name) => set({ playerName: name }),
  reset: () => {
    forgetFinishedSeat(get().rematchContext);
    const { gameId, playerId } = get();
    if (gameId && playerId) forgetPlayerToken(gameId, playerId);
    set(initialState);
  },
  clearError: () => set({ error: null }),
  };
});
