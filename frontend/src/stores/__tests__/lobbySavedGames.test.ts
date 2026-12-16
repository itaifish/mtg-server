import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ApiError } from '../../api/client';
import type { MtgApiClient } from '../../api/client';
import { forgetAllPlayerTokens, markActiveSeat, playerTokenFor, rememberPlayerToken } from '../../api/playerTokens';
import { GAME_FINISHED_MESSAGE, SEAT_CHECK_FAILED_MESSAGE, SEAT_GONE_MESSAGE, useLobbyStore } from '../lobbyStore';
import { GameStatus } from '../../types/enums';
import type { GetGameStateRequest, GetGameStateResponse } from '../../types/api';

function player(playerId: string, name: string) {
  return { playerId, name, lifeTotal: 20, ready: true, handSize: 7, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 };
}

function state(gameId: string, status: GameStatus = GameStatus.IN_PROGRESS): GetGameStateResponse {
  return { gameId, status, players: [player('p1', 'Alice'), player('p2', 'Bob')], turnNumber: 4, actionCount: 12 };
}

function clientAnswering(answers: Record<string, GetGameStateResponse | Error>): MtgApiClient {
  return {
    getGameState: vi.fn((req: GetGameStateRequest) => {
      const answer = answers[req.gameId];
      return answer instanceof Error ? Promise.reject(answer) : Promise.resolve(answer);
    }),
    getMatch: vi.fn().mockRejectedValue(new ApiError(404, 'not part of a match', 'NotFoundError')),
  } as unknown as MtgApiClient;
}

const notFound = () => new ApiError(404, 'game not found', 'NotFoundError');
const unauthorized = () => new ApiError(401, 'bad token', 'UnauthorizedError');

describe('lobby saved games', () => {
  beforeEach(() => {
    useLobbyStore.getState().reset();
    forgetAllPlayerTokens();
    sessionStorage.clear();
    localStorage.clear();
  });

  it('lists the saved seats the server still accepts', async () => {
    rememberPlayerToken('g1', 'p1', 'secret-1');
    const client = clientAnswering({ g1: state('g1') });

    await useLobbyStore.getState().loadSavedGames(client);

    expect(client.getGameState).toHaveBeenCalledWith({ gameId: 'g1', playerId: 'p1' });
    expect(useLobbyStore.getState().savedGames).toEqual([
      { gameId: 'g1', playerId: 'p1', playerName: 'Alice', opponentNames: ['Bob'], status: GameStatus.IN_PROGRESS, turnNumber: 4 },
    ]);
    expect(useLobbyStore.getState().notice).toBeNull();
  });

  it('forgets a seat in a game that is gone and says so', async () => {
    rememberPlayerToken('g1', 'p1', 'secret-1');
    rememberPlayerToken('g2', 'p1', 'secret-2');

    await useLobbyStore.getState().loadSavedGames(clientAnswering({ g1: notFound(), g2: unauthorized() }));

    expect(useLobbyStore.getState().savedGames).toEqual([]);
    expect(useLobbyStore.getState().notice).toBe(SEAT_GONE_MESSAGE);
    expect(playerTokenFor('g1', 'p1')).toBeUndefined();
    expect(playerTokenFor('g2', 'p1')).toBeUndefined();
  });

  it('forgets a seat in a finished game without a notice', async () => {
    rememberPlayerToken('g1', 'p1', 'secret-1');

    await useLobbyStore.getState().loadSavedGames(clientAnswering({ g1: state('g1', GameStatus.FINISHED) }));

    expect(useLobbyStore.getState().savedGames).toEqual([]);
    expect(useLobbyStore.getState().notice).toBeNull();
    expect(playerTokenFor('g1', 'p1')).toBeUndefined();
  });

  it('forgets a seat whose player is not in the game', async () => {
    rememberPlayerToken('g1', 'p9', 'secret-1');

    await useLobbyStore.getState().loadSavedGames(clientAnswering({ g1: state('g1') }));

    expect(useLobbyStore.getState().savedGames).toEqual([]);
    expect(playerTokenFor('g1', 'p9')).toBeUndefined();
  });

  it('keeps a seat when the server cannot be reached', async () => {
    rememberPlayerToken('g1', 'p1', 'secret-1');

    await useLobbyStore.getState().loadSavedGames(clientAnswering({ g1: new TypeError('Failed to fetch') }));

    expect(playerTokenFor('g1', 'p1')).toBe('secret-1');
    expect(useLobbyStore.getState().notice).toBeNull();
  });

  it('takes the seat on resume and returns the status', async () => {
    rememberPlayerToken('g1', 'p1', 'secret-1');
    rememberPlayerToken('g1', 'p2', 'secret-2');

    const status = await useLobbyStore.getState().resumeGame(clientAnswering({ g1: state('g1') }), { gameId: 'g1', playerId: 'p1' });

    expect(status).toBe(GameStatus.IN_PROGRESS);
    expect(useLobbyStore.getState()).toMatchObject({ gameId: 'g1', playerId: 'p1', playerName: 'Alice' });
    expect(useLobbyStore.getState().restoreSeat('g1')).toBe(true);
    expect(useLobbyStore.getState().playerId).toBe('p1');
  });

  it('removes the entry when resume finds the seat rejected', async () => {
    rememberPlayerToken('g1', 'p1', 'secret-1');
    await useLobbyStore.getState().loadSavedGames(clientAnswering({ g1: state('g1') }));

    const status = await useLobbyStore.getState().resumeGame(clientAnswering({ g1: unauthorized() }), { gameId: 'g1', playerId: 'p1' });

    expect(status).toBeNull();
    expect(useLobbyStore.getState().gameId).toBeNull();
    expect(useLobbyStore.getState().savedGames).toEqual([]);
    expect(useLobbyStore.getState().notice).toBe(SEAT_GONE_MESSAGE);
    expect(playerTokenFor('g1', 'p1')).toBeUndefined();
  });

  it('says the game finished when resume finds it over', async () => {
    rememberPlayerToken('g1', 'p1', 'secret-1');

    await useLobbyStore.getState().resumeGame(clientAnswering({ g1: state('g1', GameStatus.FINISHED) }), { gameId: 'g1', playerId: 'p1' });

    expect(useLobbyStore.getState().notice).toBe(GAME_FINISHED_MESSAGE);
  });

  it('keeps the entry when resume cannot reach the server', async () => {
    rememberPlayerToken('g1', 'p1', 'secret-1');
    await useLobbyStore.getState().loadSavedGames(clientAnswering({ g1: state('g1') }));

    await useLobbyStore.getState().resumeGame(clientAnswering({ g1: new TypeError('Failed to fetch') }), { gameId: 'g1', playerId: 'p1' });

    expect(useLobbyStore.getState().savedGames).toHaveLength(1);
    expect(useLobbyStore.getState().notice).toBe(SEAT_CHECK_FAILED_MESSAGE);
  });

  it('forgets every saved game', async () => {
    rememberPlayerToken('g1', 'p1', 'secret-1');
    await useLobbyStore.getState().loadSavedGames(clientAnswering({ g1: state('g1') }));

    useLobbyStore.getState().forgetSavedGames();

    expect(useLobbyStore.getState().savedGames).toEqual([]);
    expect(playerTokenFor('g1', 'p1')).toBeUndefined();
    expect(localStorage.length).toBe(0);
  });

  it('restores the seat this tab played when the browser holds two in one game', () => {
    rememberPlayerToken('g1', 'p1', 'secret-1');
    rememberPlayerToken('g1', 'p2', 'secret-2');
    markActiveSeat('g1', 'p1');

    expect(useLobbyStore.getState().restoreSeat('g1')).toBe(true);
    expect(useLobbyStore.getState().playerId).toBe('p1');
  });

  it('does not guess between two seats in one game from another tab', () => {
    rememberPlayerToken('g1', 'p1', 'secret-1');
    rememberPlayerToken('g1', 'p2', 'secret-2');
    sessionStorage.clear();

    expect(useLobbyStore.getState().restoreSeat('g1')).toBe(false);
  });
});
