import { ApiError } from '@/api/client';
import type { MtgApiClient } from '@/api/client';
import { useLobbyStore } from '@/stores/lobbyStore';
import type { RematchContext } from '@/stores/lobbyStore';
import { MatchStatus } from '@/types/enums';
import type { MatchLength } from '@/types/enums';
import { deckNameFor, rememberDeckName } from './deckNames';

const NOT_FOUND_STATUS = 404;
/** The words a failed rematch shows. */
export const REMATCH_TEXT = {
  notStarted: 'The rematch could not be started.',
} as const;
/** The server's limit on a game name (`GameName` in the Smithy model). */
export const MAX_GAME_NAME_LENGTH = 64;
/** How many characters of the finished game's id tag the rematch name. */
export const REMATCH_TAG_LENGTH = 8;
/** Matches the rematch tag at the end of a name, so a rematch of a rematch keeps one tag. */
const REMATCH_TAG_PATTERN = / \(rematch(?: [^)]*)?\)$/;
/**
 * How long a player who just opened a rematch lobby waits before looking for
 * the opponent's. Both players may click at once, and the opponent's lobby
 * shows on the server only once the server has created it.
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
 * id, so both players of that game recognize it in the lobby list. The
 * server decides which lobby a rematch joins, so the name is only a label.
 */
export function rematchGameName(gameName: string, finishedGameId: string): string {
  const tag = ` (rematch ${finishedGameId.slice(0, REMATCH_TAG_LENGTH)})`;
  const base = gameName.replace(REMATCH_TAG_PATTERN, '');
  return `${base.slice(0, MAX_GAME_NAME_LENGTH - tag.length)}${tag}`;
}

const waitForOpponentLobby = () => new Promise<void>((resolve) => setTimeout(resolve, REMATCH_SETTLE_MS));

type MatchOfGame =
  | { kind: 'standalone' }
  | { kind: 'finished'; length: MatchLength }
  | { kind: 'running' };

async function matchOf(client: MtgApiClient, gameId: string): Promise<MatchOfGame> {
  try {
    const { match } = await client.getMatch(gameId);
    if (match.status === MatchStatus.FINISHED) {
      return { kind: 'finished', length: match.length };
    }
    return { kind: 'running' };
  } catch (e) {
    if (e instanceof ApiError && e.status !== NOT_FOUND_STATUS) throw e;
    return { kind: 'standalone' };
  }
}

function rememberContext(context: RematchContext) {
  useLobbyStore.setState({ rematchContext: context });
}

/**
 * Starts the next game with the same players and decks. The first player to
 * ask creates a lobby and offers it to the server. The second player's
 * request reads that lobby and joins it. When both create one, the server
 * keeps the first offer and answers both offers with it, so the other player
 * moves into it. A finished match starts a new match of the same length.
 *
 * A failed attempt puts the browser back in the finished game, so its result
 * screen and its Rematch button stay on screen.
 */
export async function startRematch(
  client: MtgApiClient,
  finishedGameId: string,
  settle: () => Promise<void> = waitForOpponentLobby,
): Promise<RematchOutcome> {
  const { lastSetup: setup, playerName, playerId } = useLobbyStore.getState();
  if (!setup) return { kind: 'noDeck' };
  if (!playerId) return { kind: 'failed', message: 'This browser holds no seat in the finished game.' };

  let match: MatchOfGame;
  try {
    match = await matchOf(client, finishedGameId);
  } catch (e) {
    return { kind: 'failed', message: e instanceof Error ? e.message : String(e) };
  }
  if (match.kind === 'running') return { kind: 'matchContinues' };

  const gameId = finishedGameId;
  const store = useLobbyStore.getState();
  const name = rematchGameName(setup.gameName, finishedGameId);
  const nextSetup = {
    format: setup.format,
    gameName: name,
    decklist: setup.decklist,
    sideboard: setup.sideboard,
    timeBank: setup.timeBank,
  };
  const contextFor = (lobbyGameId: string): RematchContext => ({
    gameId,
    finishedGameId,
    finishedPlayerId: playerId,
    lobbyGameId,
  });

  if (setup.botOpponent) {
    // The bot never asks for a rematch, so no lobby is offered or awaited:
    // a new game against the bot starts at once.
    const createdGameId = await store.createGame(
      client,
      setup.format,
      name,
      playerName,
      setup.decklist,
      setup.sideboard,
      setup.timeBank,
      match.kind === 'finished' ? match.length : undefined,
      setup.botOpponent,
    );
    if (createdGameId === null) {
      return { kind: 'failed', message: useLobbyStore.getState().error ?? REMATCH_TEXT.notStarted };
    }
    const deckName = deckNameFor(finishedGameId);
    if (deckName) rememberDeckName(createdGameId, deckName);
    return { kind: 'created', gameId: createdGameId };
  }

  try {
    const open = await store.readRematchLobby(client, gameId, playerId);
    if (open !== null && open !== finishedGameId) {
      await store.joinGame(client, open, playerName, setup.decklist, setup.sideboard);
      const { error } = useLobbyStore.getState();
      if (error !== null) return { kind: 'failed', message: error };
      rememberContext(contextFor(open));
      useLobbyStore.setState({ lastSetup: nextSetup });
      return { kind: 'joined', gameId: open };
    }

    const createdGameId = await store.createGame(
      client,
      setup.format,
      name,
      playerName,
      setup.decklist,
      setup.sideboard,
      setup.timeBank,
      match.kind === 'finished' ? match.length : undefined,
    );
    if (createdGameId === null) {
      return { kind: 'failed', message: useLobbyStore.getState().error ?? REMATCH_TEXT.notStarted };
    }
    const context = contextFor(createdGameId);
    const lobbyPlayerId = useLobbyStore.getState().playerId;
    const { rematchGameId } = await client.offerRematch({
      gameId,
      playerId,
      rematchGameId: createdGameId,
      ...(lobbyPlayerId !== null && { lobbyPlayerId }),
    });
    await settle();
    const joined = await useLobbyStore.getState().followRematchLobby(client, context, rematchGameId ?? null);
    useLobbyStore.setState({ lastSetup: nextSetup });
    const deckName = deckNameFor(finishedGameId);
    if (deckName) rememberDeckName(joined, deckName);
    return joined === createdGameId
      ? { kind: 'created', gameId: joined }
      : { kind: 'joined', gameId: joined };
  } catch (e) {
    await useLobbyStore.getState().returnToSeat(client, { gameId: finishedGameId, playerId });
    return { kind: 'failed', message: e instanceof Error ? e.message : String(e) };
  }
}

/**
 * The lobby poll for a player waiting in a rematch lobby with one player.
 * The opponent may have opened and offered a lobby since the last poll, so
 * this asks the server and moves to the lobby it holds. Returns the lobby
 * joined, or null when this player stays.
 */
export async function yieldToRecordedLobby(
  client: MtgApiClient,
  alone: boolean,
): Promise<string | null> {
  if (!alone) return null;
  return useLobbyStore.getState().yieldRematch(client);
}