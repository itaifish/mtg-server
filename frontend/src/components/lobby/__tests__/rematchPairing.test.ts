import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ApiError } from '@/api/client';
import type { MtgApiClient } from '@/api/client';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameFormat, GameStatus } from '@/types/enums';
import { MAX_GAME_NAME_LENGTH, rematchGameName, startRematch } from '../rematch';

const FINISHED = '0f3c9a2e-6b1d-4c8e-9a7f-2d5e8b1c4a60';
const REMATCH_NAME = 'Friday Night (rematch 0f3c9a2e)';
const DECK = [{ cardName: 'Mountain', count: 20 }];

function lobbyGame(gameId: string, name = REMATCH_NAME) {
  return { gameId, name, format: GameFormat.MODERN, playerCount: 1, status: GameStatus.WAITING_FOR_PLAYERS };
}

function hostedByBob() {
  return { gameId: 'x', status: GameStatus.WAITING_FOR_PLAYERS, players: [{ playerId: 'h', name: 'Bob' }], turnNumber: 0, actionCount: 0 };
}

/** The lobby list is empty until this player has created a game, then shows `afterCreate`. */
function client(createdGameId: string, afterCreate: ReturnType<typeof lobbyGame>[], overrides: Partial<Record<keyof MtgApiClient, unknown>> = {}) {
  let created = false;
  return {
    getMatch: vi.fn().mockRejectedValue(new ApiError(404, 'no match', 'NotFoundError')),
    listGames: vi.fn(() => Promise.resolve({ games: created ? afterCreate : [] })),
    getGameState: vi.fn().mockResolvedValue(hostedByBob()),
    createGame: vi.fn(() => {
      created = true;
      return Promise.resolve({ gameId: createdGameId, playerId: 'p3' });
    }),
    joinGame: vi.fn().mockResolvedValue({ playerId: 'p4' }),
    leaveGame: vi.fn().mockResolvedValue({}),
    ...overrides,
  } as unknown as MtgApiClient;
}

describe('rematch pairing', () => {
  beforeEach(() => {
    localStorage.clear();
    sessionStorage.clear();
    useLobbyStore.getState().reset();
    useLobbyStore.setState({
      gameId: FINISHED,
      playerId: 'p1',
      playerName: 'Alice',
      lastSetup: { format: GameFormat.MODERN, gameName: 'Friday Night', decklist: DECK, sideboard: [] },
    });
  });

  it('moves to the opponent lobby with the smaller game id when both created one', async () => {
    const settle = vi.fn(() => Promise.resolve());
    const api = client('b-game', [lobbyGame('a-game')]);

    await expect(startRematch(api, FINISHED, ['Bob'], settle)).resolves.toEqual({ kind: 'joined', gameId: 'a-game' });

    expect(settle).toHaveBeenCalledOnce();
    expect(api.leaveGame).toHaveBeenCalledWith({ gameId: 'b-game', playerId: 'p3' });
    expect(api.joinGame).toHaveBeenCalledWith({ gameId: 'a-game', playerName: 'Alice', decklist: DECK, sideboard: [] });
  });

  it('keeps its lobby when the opponent lobby has the larger game id', async () => {
    const api = client('a-game', [lobbyGame('b-game')]);

    await expect(startRematch(api, FINISHED, ['Bob'], () => Promise.resolve())).resolves.toEqual({ kind: 'created', gameId: 'a-game' });

    expect(api.leaveGame).not.toHaveBeenCalled();
    expect(api.joinGame).not.toHaveBeenCalled();
  });

  it('keeps its lobby when leaving fails', async () => {
    const api = client('b-game', [lobbyGame('a-game')], { leaveGame: vi.fn().mockRejectedValue(new Error('server down')) });

    await expect(startRematch(api, FINISHED, ['Bob'], () => Promise.resolve())).resolves.toEqual({ kind: 'created', gameId: 'b-game' });

    expect(api.joinGame).not.toHaveBeenCalled();
    expect(useLobbyStore.getState().error).toBeNull();
  });

  it('does not wait when it joins an open lobby', async () => {
    const settle = vi.fn(() => Promise.resolve());
    const api = client('unused', [], { listGames: vi.fn().mockResolvedValue({ games: [lobbyGame('open')] }) });

    await expect(startRematch(api, FINISHED, ['Bob'], settle)).resolves.toEqual({ kind: 'joined', gameId: 'open' });

    expect(settle).not.toHaveBeenCalled();
  });

  it('ignores a lobby named for the game but not tagged with the finished game', async () => {
    const api = client('new-game', [], {
      listGames: vi.fn().mockResolvedValue({ games: [lobbyGame('copy', 'Friday Night (rematch)')] }),
    });

    await expect(startRematch(api, FINISHED, ['Bob'], () => Promise.resolve())).resolves.toEqual({ kind: 'created', gameId: 'new-game' });

    expect(api.joinGame).not.toHaveBeenCalled();
    expect(api.createGame).toHaveBeenCalledWith(expect.objectContaining({ gameName: REMATCH_NAME }));
  });
});

describe('rematchGameName tag', () => {
  it('replaces the tag of an earlier rematch', () => {
    expect(rematchGameName('Friday Night (rematch 11111111)', FINISHED)).toBe(REMATCH_NAME);
    expect(rematchGameName('Friday Night (rematch)', FINISHED)).toBe(REMATCH_NAME);
  });

  it('shortens a long name to fit the server limit and keeps the tag', () => {
    const name = rematchGameName('x'.repeat(MAX_GAME_NAME_LENGTH), FINISHED);

    expect(name).toHaveLength(MAX_GAME_NAME_LENGTH);
    expect(name.endsWith(' (rematch 0f3c9a2e)')).toBe(true);
  });
});
