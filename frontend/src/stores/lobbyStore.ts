import { create } from 'zustand';
import type { MtgApiClient } from '../api/client';
import { rememberedSeats } from '../api/playerTokens';
import type { GameFormat, GameStatus } from '../types/enums';
import type { DecklistEntry } from '../types/models';

const REMATCH_SUFFIX = ' (rematch)';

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
  ) => Promise<void>;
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
   * Takes back a seat this tab still holds a token for, after a page reload
   * emptied the store. With `gameId`, a seat in that game. Without it, the
   * seat when the tab holds exactly one. Returns whether a seat was taken.
   */
  restoreSeat: (gameId?: string) => boolean;
  /**
   * Creates a new game with the format, name and deck of the last one. The
   * server has no rematch, so the opponent joins the new game from the lobby.
   * Returns whether the game was created.
   */
  rematch: (client: MtgApiClient) => Promise<boolean>;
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
};

function rematchName(gameName: string): string {
  return gameName.endsWith(REMATCH_SUFFIX) ? gameName : `${gameName}${REMATCH_SUFFIX}`;
}

export const useLobbyStore = create<LobbyState & LobbyActions>()((set, get) => ({
  ...initialState,

  fetchGames: async (client, params) => {
    try {
      const res = await client.listGames(params);
      set({ games: res.games });
    } catch {
      // The lobby polls this list, so the next poll retries.
    }
  },

  createGame: async (client, format, gameName, playerName, decklist, sideboard = []) => {
    set({ isCreating: true, error: null });
    try {
      const res = await client.createGame({ format, gameName, playerName, decklist, sideboard });
      set({
        gameId: res.gameId,
        playerId: res.playerId,
        playerName,
        isCreating: false,
        lastSetup: { format, gameName, decklist, sideboard },
      });
    } catch (e) {
      set({ isCreating: false, error: e instanceof Error ? e.message : 'Failed to create game' });
    }
  },

  joinGame: async (client, gameId, playerName, decklist, sideboard = []) => {
    set({ isJoining: true, error: null });
    try {
      const res = await client.joinGame({ gameId, playerName, decklist, sideboard });
      const listed = get().games.find((game) => game.gameId === gameId);
      set({
        gameId,
        playerId: res.playerId,
        playerName,
        isJoining: false,
        lastSetup: listed
          ? { format: listed.format, gameName: listed.name, decklist, sideboard }
          : null,
      });
    } catch (e) {
      set({ isJoining: false, error: e instanceof Error ? e.message : 'Failed to join game' });
    }
  },

  leaveGame: async (client) => {
    const { gameId, playerId } = get();
    if (!gameId || !playerId) return;
    try {
      await client.leaveGame({ gameId, playerId });
      set({ gameId: null, playerId: null });
    } catch (e) {
      set({ error: e instanceof Error ? e.message : 'Failed to leave game' });
    }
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
    const seats = rememberedSeats(gameId);
    const seat = gameId === undefined && seats.length !== 1 ? undefined : seats[0];
    if (!seat) return false;
    set({ gameId: seat.gameId, playerId: seat.playerId });
    return true;
  },

  rematch: async (client) => {
    const { lastSetup, playerName, gameId: finishedGameId } = get();
    if (!lastSetup) return false;
    await get().createGame(
      client,
      lastSetup.format,
      rematchName(lastSetup.gameName),
      playerName,
      lastSetup.decklist,
      lastSetup.sideboard,
    );
    const { gameId, error } = get();
    return error === null && gameId !== null && gameId !== finishedGameId;
  },

  setPlayerName: (name) => set({ playerName: name }),
  reset: () => set(initialState),
  clearError: () => set({ error: null }),
}));
