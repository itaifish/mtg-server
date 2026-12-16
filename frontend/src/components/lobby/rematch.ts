import { ApiError } from '@/api/client';
import type { MtgApiClient } from '@/api/client';
import { rememberedSeats } from '@/api/playerTokens';
import { useLobbyStore } from '@/stores/lobbyStore';
import type { GameSetup, GameSummary } from '@/stores/lobbyStore';
import { GameStatus, MatchStatus } from '@/types/enums';
import type { MatchLength } from '@/types/enums';
import { SEATS_PER_GAME } from '@/utils/gameStatusLabels';
import { deckNameFor, rememberDeckName } from './deckNames';

export const REMATCH_SUFFIX = ' (rematch)';
const REMATCH_SEARCH_LIMIT = 20;
const NOT_FOUND_STATUS = 404;

export type RematchOutcome =
  | { kind: 'created'; gameId: string }
  | { kind: 'joined'; gameId: string }
  /** The finished game was one game of a match that is still running. */
  | { kind: 'matchContinues' }
  | { kind: 'noDeck' }
  | { kind: 'failed'; message: string };

export function rematchGameName(gameName: string): string {
  return gameName.endsWith(REMATCH_SUFFIX) ? gameName : `${gameName}${REMATCH_SUFFIX}`;
}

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
 * Starts the next game with the same players and decks. The first player to ask creates a game
 * named after the finished one, and the second player's request joins it. A finished match
 * starts a new match of the same length.
 */
export async function startRematch(
  client: MtgApiClient,
  finishedGameId: string,
  opponentNames: readonly string[],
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

  const name = rematchGameName(setup.gameName);
  const openGameId = await findOpponentRematch(client, setup, name, finishedGameId, opponentNames);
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
