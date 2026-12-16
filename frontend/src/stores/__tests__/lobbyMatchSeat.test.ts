import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ApiError } from '../../api/client';
import type { MtgApiClient } from '../../api/client';
import { forgetAllPlayerTokens, playerTokenFor, rememberPlayerToken } from '../../api/playerTokens';
import { GAME_FINISHED_MESSAGE, SEAT_CHECK_FAILED_MESSAGE, useLobbyStore } from '../lobbyStore';
import { GameStatus, MatchLength, MatchStatus } from '../../types/enums';
import type { GetGameStateRequest, GetGameStateResponse, MatchView } from '../../types/api';

const FIRST = 'g1';
const SECOND = 'g2';
const PLAYER = 'p1';
const TOKEN = 'secret-1';

function player(playerId: string, name: string) {
  return { playerId, name, lifeTotal: 20, ready: true, handSize: 7, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 };
}

function state(gameId: string, status: GameStatus): GetGameStateResponse {
  return { gameId, status, players: [player(PLAYER, 'Alice'), player('p2', 'Bob')], turnNumber: 4, actionCount: 12 };
}

function match(status: MatchStatus, currentGameId: string): MatchView {
  return {
    matchId: 'm1',
    length: MatchLength.BEST_OF_THREE,
    status,
    players: [
      { playerId: PLAYER, name: 'Alice', wins: 0, deckSubmitted: true },
      { playerId: 'p2', name: 'Bob', wins: 1, deckSubmitted: true },
    ],
    games: [
      { gameNumber: 1, gameId: FIRST, finished: true, winnerId: 'p2' },
      ...(currentGameId === SECOND ? [{ gameNumber: 2, gameId: SECOND, finished: status === MatchStatus.FINISHED }] : []),
    ],
    currentGameId,
  };
}

function clientWith(states: Record<string, GetGameStateResponse>, matchAnswer: MatchView | Error): MtgApiClient {
  return {
    getGameState: vi.fn((req: GetGameStateRequest) => Promise.resolve(states[req.gameId])),
    getMatch: vi.fn(() => (matchAnswer instanceof Error ? Promise.reject(matchAnswer) : Promise.resolve({ match: matchAnswer }))),
  } as unknown as MtgApiClient;
}

describe('lobby seats in a match', () => {
  beforeEach(() => {
    useLobbyStore.getState().reset();
    forgetAllPlayerTokens();
    sessionStorage.clear();
    localStorage.clear();
    rememberPlayerToken(FIRST, PLAYER, TOKEN);
  });

  it('keeps the seat of a finished game while the match sideboards', async () => {
    const client = clientWith({ [FIRST]: state(FIRST, GameStatus.FINISHED) }, match(MatchStatus.SIDEBOARDING, FIRST));

    await useLobbyStore.getState().loadSavedGames(client);

    expect(client.getMatch).toHaveBeenCalledWith(FIRST, PLAYER);
    expect(useLobbyStore.getState().savedGames).toMatchObject([{ gameId: FIRST, playerId: PLAYER, status: GameStatus.FINISHED }]);
    expect(playerTokenFor(FIRST, PLAYER)).toBe(TOKEN);
  });

  it('moves the seat to the next game of the match', async () => {
    const client = clientWith(
      { [FIRST]: state(FIRST, GameStatus.FINISHED), [SECOND]: state(SECOND, GameStatus.IN_PROGRESS) },
      match(MatchStatus.IN_GAME, SECOND),
    );

    await useLobbyStore.getState().loadSavedGames(client);

    expect(useLobbyStore.getState().savedGames).toMatchObject([{ gameId: SECOND, playerId: PLAYER, status: GameStatus.IN_PROGRESS }]);
    expect(playerTokenFor(SECOND, PLAYER)).toBe(TOKEN);
  });

  it('lists the next game once when the browser holds seats in both games', async () => {
    rememberPlayerToken(SECOND, PLAYER, TOKEN);
    const client = clientWith(
      { [FIRST]: state(FIRST, GameStatus.FINISHED), [SECOND]: state(SECOND, GameStatus.IN_PROGRESS) },
      match(MatchStatus.IN_GAME, SECOND),
    );

    await useLobbyStore.getState().loadSavedGames(client);

    expect(useLobbyStore.getState().savedGames.map((game) => game.gameId)).toEqual([SECOND]);
  });

  it('resumes into the next game of the match', async () => {
    const client = clientWith(
      { [FIRST]: state(FIRST, GameStatus.FINISHED), [SECOND]: state(SECOND, GameStatus.IN_PROGRESS) },
      match(MatchStatus.IN_GAME, SECOND),
    );

    const status = await useLobbyStore.getState().resumeGame(client, { gameId: FIRST, playerId: PLAYER });

    expect(status).toBe(GameStatus.IN_PROGRESS);
    expect(useLobbyStore.getState()).toMatchObject({ gameId: SECOND, playerId: PLAYER });
  });

  it('forgets every game of a finished match', async () => {
    rememberPlayerToken(SECOND, PLAYER, TOKEN);
    const client = clientWith(
      { [FIRST]: state(FIRST, GameStatus.FINISHED), [SECOND]: state(SECOND, GameStatus.FINISHED) },
      match(MatchStatus.FINISHED, SECOND),
    );

    await useLobbyStore.getState().loadSavedGames(client);

    expect(useLobbyStore.getState().savedGames).toEqual([]);
    expect(playerTokenFor(FIRST, PLAYER)).toBeUndefined();
    expect(playerTokenFor(SECOND, PLAYER)).toBeUndefined();
  });

  it('says the game finished when resume finds the match over', async () => {
    const client = clientWith({ [FIRST]: state(FIRST, GameStatus.FINISHED) }, match(MatchStatus.FINISHED, FIRST));

    await useLobbyStore.getState().resumeGame(client, { gameId: FIRST, playerId: PLAYER });

    expect(useLobbyStore.getState().notice).toBe(GAME_FINISHED_MESSAGE);
  });

  it('keeps the seat when the match cannot be read', async () => {
    const client = clientWith({ [FIRST]: state(FIRST, GameStatus.FINISHED) }, new ApiError(500, 'boom', 'ServerError'));

    await useLobbyStore.getState().resumeGame(client, { gameId: FIRST, playerId: PLAYER });

    expect(playerTokenFor(FIRST, PLAYER)).toBe(TOKEN);
    expect(useLobbyStore.getState().notice).toBe(SEAT_CHECK_FAILED_MESSAGE);
  });
});
