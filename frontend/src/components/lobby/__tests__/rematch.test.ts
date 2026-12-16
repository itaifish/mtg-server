import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ApiError } from '@/api/client';
import type { MtgApiClient } from '@/api/client';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameFormat, MatchLength, MatchStatus } from '@/types/enums';
import { deckNameFor, rememberDeckName } from '../deckNames';
import { rematchGameName, startRematch } from '../rematch';

const FINISHED = 'game-1';
const DECK = [{ cardName: 'Mountain', count: 20 }];
const SIDEBOARD = [{ cardName: 'Blood Moon', count: 2 }];
const REMATCH_NAME = 'Friday Night (rematch game-1)';
const noWait = () => Promise.resolve();

type Offer = { gameId: string; playerId: string; rematchGameId?: string };

/** No lobby is recorded until a test says otherwise. */
function offerRematch(recorded: { current?: string } = {}) {
  return vi.fn((request: Offer) => Promise.resolve({
    rematchGameId: request.rematchGameId ?? recorded.current,
  }));
}

function client(overrides: Partial<Record<keyof MtgApiClient, unknown>> = {}): MtgApiClient {
  return {
    getMatch: vi.fn().mockRejectedValue(new ApiError(404, 'no match', 'NotFoundError')),
    offerRematch: offerRematch(),
    createGame: vi.fn().mockResolvedValue({ gameId: 'new-game', playerId: 'p3', playerToken: 't' }),
    joinGame: vi.fn().mockResolvedValue({ playerId: 'p4', playerToken: 't' }),
    leaveGame: vi.fn().mockResolvedValue({}),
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

  it('offers the lobby it creates and stays in it', async () => {
    const api = client();
    rememberDeckName(FINISHED, 'Boros Energy');

    await expect(startRematch(api, FINISHED, ['Bob'], noWait)).resolves.toEqual({ kind: 'created', gameId: 'new-game' });

    expect(api.createGame).toHaveBeenCalledWith(expect.objectContaining({
      format: GameFormat.MODERN,
      gameName: REMATCH_NAME,
      playerName: 'Alice',
      decklist: DECK,
      sideboard: SIDEBOARD,
      matchLength: undefined,
    }));
    expect(api.offerRematch).toHaveBeenCalledWith({ gameId: FINISHED, playerId: 'p1', rematchGameId: 'new-game' });
    expect(api.joinGame).not.toHaveBeenCalled();
    expect(deckNameFor('new-game')).toBe('Boros Energy');
    expect(useLobbyStore.getState().lastSetup?.gameName).toBe(REMATCH_NAME);
    expect(useLobbyStore.getState().rematchContext).toEqual({
      gameId: FINISHED,
      finishedGameId: FINISHED,
      lobbyGameId: 'new-game',
    });
  });

  it('joins the lobby the server already holds', async () => {
    const recorded: { current?: string } = { current: 'opened' };
    const api = client({ offerRematch: offerRematch(recorded) });

    await expect(startRematch(api, FINISHED, ['Bob'], noWait)).resolves.toEqual({ kind: 'joined', gameId: 'opened' });

    expect(api.joinGame).toHaveBeenCalledWith({
      gameId: 'opened', playerName: 'Alice', decklist: DECK, sideboard: SIDEBOARD,
    });
    expect(api.createGame).not.toHaveBeenCalled();
    expect(useLobbyStore.getState().lastSetup).toMatchObject({ gameName: REMATCH_NAME, decklist: DECK });
  });

  it('moves to the lobby the opponent offered first', async () => {
    let offered: string | undefined;
    const api = client({
      offerRematch: vi.fn((request: Offer) => {
        if (request.rematchGameId !== undefined) {
          offered = request.rematchGameId;
          return Promise.resolve({ rematchGameId: offered });
        }
        return Promise.resolve({ rematchGameId: offered === undefined ? undefined : 'theirs' });
      }),
    });

    await expect(startRematch(api, FINISHED, ['Bob'], noWait)).resolves.toEqual({ kind: 'joined', gameId: 'theirs' });

    expect(api.leaveGame).toHaveBeenCalledWith({ gameId: 'new-game', playerId: 'p3' });
    expect(api.joinGame).toHaveBeenCalledWith({
      gameId: 'theirs', playerName: 'Alice', decklist: DECK, sideboard: SIDEBOARD,
    });
  });

  it('does not join a same-named lobby the server did not record', async () => {
    const api = client({
      listGames: vi.fn().mockResolvedValue({
        games: [{
          gameId: 'stranger',
          name: REMATCH_NAME,
          format: GameFormat.MODERN,
          playerCount: 1,
          status: 'WAITING_FOR_PLAYERS',
        }],
      }),
    });

    await expect(startRematch(api, FINISHED, ['Bob'], noWait)).resolves.toEqual({ kind: 'created', gameId: 'new-game' });

    expect(api.listGames).not.toHaveBeenCalled();
    expect(api.joinGame).not.toHaveBeenCalled();
  });

  it('starts a new match of the same length after a finished match', async () => {
    const api = client({
      getMatch: vi.fn().mockResolvedValue({
        match: {
          status: MatchStatus.FINISHED,
          length: MatchLength.BEST_OF_THREE,
          currentGameId: 'game-3',
        },
      }),
    });

    await startRematch(api, FINISHED, ['Bob'], noWait);

    expect(api.createGame).toHaveBeenCalledWith(expect.objectContaining({ matchLength: MatchLength.BEST_OF_THREE }));
    expect(api.offerRematch).toHaveBeenCalledWith({
      gameId: FINISHED, playerId: 'p1', rematchGameId: 'new-game',
    });
  });

  it('leaves a running match to its next game', async () => {
    const api = client({
      getMatch: vi.fn().mockResolvedValue({ match: { status: MatchStatus.SIDEBOARDING, length: MatchLength.BEST_OF_THREE } }),
    });

    await expect(startRematch(api, FINISHED, ['Bob'], noWait)).resolves.toEqual({ kind: 'matchContinues' });

    expect(api.createGame).not.toHaveBeenCalled();
    expect(api.offerRematch).not.toHaveBeenCalled();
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