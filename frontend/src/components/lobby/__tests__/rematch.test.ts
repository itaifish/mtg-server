import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ApiError } from '@/api/client';
import type { MtgApiClient } from '@/api/client';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameFormat, GameStatus, MatchLength, MatchStatus } from '@/types/enums';
import { deckNameFor, rememberDeckName } from '../deckNames';
import { rematchGameName, startRematch } from '../rematch';

const FINISHED = 'game-1';
const DECK = [{ cardName: 'Mountain', count: 20 }];
const SIDEBOARD = [{ cardName: 'Blood Moon', count: 2 }];
const REMATCH_NAME = 'Friday Night (rematch game-1)';
const noWait = () => Promise.resolve();

function lobbyGame(gameId: string, overrides: Partial<{ name: string; playerCount: number; format: GameFormat }> = {}) {
  return {
    gameId,
    name: REMATCH_NAME,
    format: GameFormat.MODERN,
    playerCount: 1,
    status: GameStatus.WAITING_FOR_PLAYERS,
    ...overrides,
  };
}

function hostedBy(name: string) {
  return { gameId: 'x', status: GameStatus.WAITING_FOR_PLAYERS, players: [{ playerId: 'h', name }], turnNumber: 0, actionCount: 0 };
}

function client(overrides: Partial<Record<keyof MtgApiClient, unknown>> = {}): MtgApiClient {
  return {
    getMatch: vi.fn().mockRejectedValue(new ApiError(404, 'no match', 'NotFoundError')),
    listGames: vi.fn().mockResolvedValue({ games: [] }),
    getGameState: vi.fn().mockResolvedValue(hostedBy('Bob')),
    createGame: vi.fn().mockResolvedValue({ gameId: 'new-game', playerId: 'p3', playerToken: 't' }),
    joinGame: vi.fn().mockResolvedValue({ playerId: 'p4', playerToken: 't' }),
    ...overrides,
  } as unknown as MtgApiClient;
}

describe('rematchGameName', () => {
  it('tags the name with the finished game once', () => {
    expect(rematchGameName('Friday Night', FINISHED)).toBe(REMATCH_NAME);
    expect(rematchGameName(REMATCH_NAME, FINISHED)).toBe(REMATCH_NAME);
  });
});

describe('startRematch', () => {
  beforeEach(() => {
    localStorage.clear();
    sessionStorage.clear();
    useLobbyStore.getState().reset();
    useLobbyStore.setState({
      gameId: FINISHED,
      playerId: 'p1',
      playerName: 'Alice',
      lastSetup: { format: GameFormat.MODERN, gameName: 'Friday Night', decklist: DECK, sideboard: SIDEBOARD },
    });
  });

  it('needs the deck of the finished game', async () => {
    useLobbyStore.setState({ lastSetup: null });
    await expect(startRematch(client(), FINISHED, ['Bob'], noWait)).resolves.toEqual({ kind: 'noDeck' });
  });

  it('creates the rematch when the opponent has not opened one', async () => {
    const api = client();
    rememberDeckName(FINISHED, 'Boros Energy');

    await expect(startRematch(api, FINISHED, ['Bob'], noWait)).resolves.toEqual({ kind: 'created', gameId: 'new-game' });

    expect(api.createGame).toHaveBeenCalledWith(expect.objectContaining({
      format: GameFormat.MODERN, gameName: REMATCH_NAME, playerName: 'Alice', decklist: DECK, sideboard: SIDEBOARD, matchLength: undefined,
    }));
    expect(deckNameFor('new-game')).toBe('Boros Energy');
    expect(useLobbyStore.getState().lastSetup?.gameName).toBe(REMATCH_NAME);
  });

  it('joins the rematch the opponent opened, with the same deck', async () => {
    const api = client({ listGames: vi.fn().mockResolvedValue({ games: [lobbyGame('opened')] }) });

    await expect(startRematch(api, FINISHED, ['Bob'], noWait)).resolves.toEqual({ kind: 'joined', gameId: 'opened' });

    expect(api.joinGame).toHaveBeenCalledWith({ gameId: 'opened', playerName: 'Alice', decklist: DECK, sideboard: SIDEBOARD });
    expect(api.createGame).not.toHaveBeenCalled();
    expect(useLobbyStore.getState().lastSetup).toMatchObject({ gameName: REMATCH_NAME, decklist: DECK });
  });

  it('skips a same-named game that someone else is hosting', async () => {
    const api = client({
      listGames: vi.fn().mockResolvedValue({ games: [lobbyGame('stranger')] }),
      getGameState: vi.fn().mockResolvedValue(hostedBy('Mallory')),
    });

    await expect(startRematch(api, FINISHED, ['Bob'], noWait)).resolves.toMatchObject({ kind: 'created' });
    expect(api.joinGame).not.toHaveBeenCalled();
  });

  it('skips games in another format, full games and different names', async () => {
    const api = client({
      listGames: vi.fn().mockResolvedValue({
        games: [
          lobbyGame('pauper', { format: GameFormat.PAUPER }),
          lobbyGame('full', { playerCount: 2 }),
          lobbyGame('other', { name: 'Friday Night (rematch) 2' }),
        ],
      }),
    });

    await expect(startRematch(api, FINISHED, ['Bob'], noWait)).resolves.toMatchObject({ kind: 'created' });
    expect(api.getGameState).not.toHaveBeenCalled();
  });

  it('starts a new match of the same length after a finished match', async () => {
    const api = client({
      getMatch: vi.fn().mockResolvedValue({ match: { status: MatchStatus.FINISHED, length: MatchLength.BEST_OF_THREE } }),
    });

    await startRematch(api, FINISHED, ['Bob'], noWait);

    expect(api.createGame).toHaveBeenCalledWith(expect.objectContaining({ matchLength: MatchLength.BEST_OF_THREE }));
  });

  it('leaves a running match to its next game', async () => {
    const api = client({
      getMatch: vi.fn().mockResolvedValue({ match: { status: MatchStatus.SIDEBOARDING, length: MatchLength.BEST_OF_THREE } }),
    });

    await expect(startRematch(api, FINISHED, ['Bob'], noWait)).resolves.toEqual({ kind: 'matchContinues' });
    expect(api.createGame).not.toHaveBeenCalled();
  });

  it('reports a server error while checking the match', async () => {
    const api = client({ getMatch: vi.fn().mockRejectedValue(new ApiError(500, 'boom', 'ServerError')) });

    await expect(startRematch(api, FINISHED, ['Bob'], noWait)).resolves.toEqual({ kind: 'failed', message: 'boom' });
  });

  it('reports a failed create', async () => {
    const api = client({ createGame: vi.fn().mockRejectedValue(new Error('server down')) });

    await expect(startRematch(api, FINISHED, ['Bob'], noWait)).resolves.toEqual({ kind: 'failed', message: 'server down' });
  });
});
