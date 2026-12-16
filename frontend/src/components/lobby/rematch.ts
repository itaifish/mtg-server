import { ApiError } from '@/api/client';
import type { MtgApiClient } from '@/api/client';
import { rememberedSeats } from '@/api/playerTokens';
import { useLobbyStore } from '@/stores/lobbyStore';
import type { GameSetup, GameSummary } from '@/stores/lobbyStore';
import { GameStatus, MatchStatus } from '@/types/enums';
import type { MatchLength } from '@/types/enums';
import { SEATS_PER_GAME } from '@/utils/gameStatusLabels';
import { deckNameFor, rememberDeckName } from './deckNames';

const REMATCH_SEARCH_LIMIT = 20;
const NOT_FOUND_STATUS = 404;
/** The server's limit on a game name (`GameName` in the Smithy model). */
export const MAX_GAME_NAME_LENGTH = 64;
/** How many characters of the finished game's id tag the rematch name. */
export const REMATCH_TAG_LENGTH = 8;
/** Matches the rematch tag at the end of a name, so a rematch of a rematch keeps one tag. */
const REMATCH_TAG_PATTERN = / \(rematch(?: [^)]*)?\)$/;
/**
 * How long a player who just opened a rematch lobby waits before looking for
 * the opponent's. Both players may click at once, and the opponent's lobby
 * shows in the list only once the server has created it.
 */
export const REMATCH_SETTLE_MS = 1500;

export type RematchOutcome =
  | { kind: 'created'; gameId: string }
  | { kind: 'joined'; gameId: string }
  /** The finished game was one game of a match that is still running. */
  | { kind: 'matchContinues' }
  | { kind: 'noDeck' }
  | { kind: 'failed'; message: string };

/**
 * The name of the rematch lobby. It carries the start of the finished game's
 * id, so both players of that game look for the same lobby and a lobby that
 * only copies the game name does not match.
 */
export function rematchGameName(gameName: string, finishedGameId: string): string {
  const tag = ` (rematch ${finishedGameId.slice(0, REMATCH_TAG_LENGTH)})`;
  const base = gameName.replace(REMATCH_TAG_PATTERN, '');
  return `${base.slice(0, MAX_GAME_NAME_LENGTH - tag.length)}${tag}`;
}

const waitForOpponentLobby = () => new Promise<void>((resolve) => setTimeout(resolve, REMATCH_SETTLE_MS));

type MatchOfGame = { kind: 'standalone' } | { kind: 'finished'; length: MatchLength } | { kind: 'running' };

async function matchOf(client: MtgApiClient, gameId: string): Promise<MatchOfGame> {
  try {
    const { match } = await client.getMatch(gameId);
    return match.status === MatchStatus.FINISHED ? { kind: 'finished', length: match.length } : { kind: 'running' };
  } catch (e) {
    if (e instanceof ApiError && e.status !== NOT_FOUND_STATUS) throw e;
    return { kind: 'standalone' };
  }
}

async function hostIsOpponent(client: MtgApiClient, game: GameSummary, opponentNames: readonly string[]): Promise<boolean> {
  try {
    const state = await client.getGameState({ gameId: game.gameId });
    return state.players.some((player) => opponentNames.includes(player.name));
  } catch {
    return false;
  }
}

/**
 * The rematch lobby the opponent already opened: same name, same format, a free seat, and the
 * opponent sitting in it. Games this browser holds a seat in are skipped.
 */
async function findOpponentRematch(
  client: MtgApiClient,
  setup: GameSetup,
  name: string,
  finishedGameId: string,
  opponentNames: readonly string[],
): Promise<string | null> {
  let games: GameSummary[];
  try {
    ({ games } = await client.listGames({ search: name, status: GameStatus.WAITING_FOR_PLAYERS, limit: REMATCH_SEARCH_LIMIT }));
  } catch {
    return null;
  }
  const candidates = games.filter((game) =>
    game.name === name
    && game.format === setup.format
    && game.playerCount < SEATS_PER_GAME
    && game.gameId !== finishedGameId
    && rememberedSeats(game.gameId).length === 0);
  for (const game of candidates) {
    if (await hostIsOpponent(client, game, opponentNames)) return game.gameId;
  }
  return null;
}

/**
 * Leaves the lobby this player just opened for the opponent's, when both opened one. Both
 * players keep the lobby with the smaller game id, so they end up in the same game.
 * Returns the game joined, or null to stay.
 */
async function yieldToOpponentLobby(
  client: MtgApiClient,
  setup: GameSetup,
  name: string,
  finishedGameId: string,
  opponentNames: readonly string[],
  createdGameId: string,
): Promise<string | null> {
  const otherGameId = await findOpponentRematch(client, setup, name, finishedGameId, opponentNames);
  if (!otherGameId || otherGameId >= createdGameId) return null;
  const store = useLobbyStore.getState();
  await store.leaveGame(client);
  if (useLobbyStore.getState().error !== null) {
    store.clearError();
    return null;
  }
  await store.joinGame(client, otherGameId, store.playerName, setup.decklist, setup.sideboard);
  return otherGameId;
}

/**
 * Starts the next game with the same players and decks. The first player to ask creates a game
 * named after the finished one, and the second player's request joins it. When both create one
 * at once, the player with the larger game id moves to the other lobby. A finished match
 * starts a new match of the same length.
 */
export async function startRematch(
  client: MtgApiClient,
  finishedGameId: string,
  opponentNames: readonly string[],
  settle: () => Promise<void> = waitForOpponentLobby,
): Promise<RematchOutcome> {
  const { lastSetup: setup, playerName } = useLobbyStore.getState();
  if (!setup) return { kind: 'noDeck' };

  let match: MatchOfGame;
  try {
    match = await matchOf(client, finishedGameId);
  } catch (e) {
    return { kind: 'failed', message: e instanceof Error ? e.message : String(e) };
  }
  if (match.kind === 'running') return { kind: 'matchContinues' };

  const name = rematchGameName(setup.gameName, finishedGameId);
  let openGameId = await findOpponentRematch(client, setup, name, finishedGameId, opponentNames);
  const store = useLobbyStore.getState();
  if (openGameId) {
    await store.joinGame(client, openGameId, playerName, setup.decklist, setup.sideboard);
  } else {
    await store.createGame(
      client,
      setup.format,
      name,
      playerName,
      setup.decklist,
      setup.sideboard,
      setup.timeBank,
      match.kind === 'finished' ? match.length : undefined,
    );
    const { gameId: createdGameId, error } = useLobbyStore.getState();
    if (error === null && createdGameId !== null) {
      await settle();
      openGameId = await yieldToOpponentLobby(client, setup, name, finishedGameId, opponentNames, createdGameId);
    }
  }

  const { gameId, error } = useLobbyStore.getState();
  if (error !== null || gameId === null || gameId === finishedGameId) {
    return { kind: 'failed', message: error ?? 'The rematch could not be started.' };
  }
  useLobbyStore.setState({ lastSetup: { ...setup, gameName: name } });
  const deckName = deckNameFor(finishedGameId);
  if (deckName) rememberDeckName(gameId, deckName);
  return openGameId ? { kind: 'joined', gameId } : { kind: 'created', gameId };
}
