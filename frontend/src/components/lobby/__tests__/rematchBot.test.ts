import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ApiError } from '@/api/client';
import type { MtgApiClient } from '@/api/client';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameFormat } from '@/types/enums';
import { startRematch } from '../rematch';

const FINISHED = 'game-1';
const NEW_GAME = 'new-game';
const DECK = [{ cardName: 'Mountain', count: 60 }];
const BOT_OPPONENT = { decklist: [{ cardName: 'Island', count: 60 }], sideboard: [] };
const REMATCH_NAME = 'Against the bot (rematch game-1)';

function client(overrides: Partial<Record<keyof MtgApiClient, unknown>> = {}): MtgApiClient {
  return {
    getMatch: vi.fn().mockRejectedValue(new ApiError(404, 'no match', 'NotFoundError')),
    offerRematch: vi.fn(),
    createGame: vi.fn().mockResolvedValue({ gameId: NEW_GAME, playerId: 'p2', playerToken: 't' }),
    joinGame: vi.fn(),
    leaveGame: vi.fn(),
    ...overrides,
  } as unknown as MtgApiClient;
}

describe('startRematch against the bot', () => {
  beforeEach(() => {
    localStorage.clear();
    sessionStorage.clear();
    useLobbyStore.getState().reset();
    useLobbyStore.setState({
      gameId: FINISHED,
      playerId: 'p1',
      playerName: 'Alice',
      lastSetup: {
        format: GameFormat.MODERN,
        gameName: 'Against the bot',
        decklist: DECK,
        sideboard: [],
        botOpponent: BOT_OPPONENT,
      },
    });
  });

  it('starts a new game against the bot and offers no lobby', async () => {
    const api = client();

    const outcome = await startRematch(api, FINISHED);

    expect(outcome).toEqual({ kind: 'created', gameId: NEW_GAME });
    expect(api.createGame).toHaveBeenCalledWith(expect.objectContaining({
      gameName: REMATCH_NAME,
      decklist: DECK,
      botOpponent: BOT_OPPONENT,
    }));
    expect(api.offerRematch).not.toHaveBeenCalled();
    expect(api.joinGame).not.toHaveBeenCalled();
    expect(useLobbyStore.getState().gameId).toBe(NEW_GAME);
    expect(useLobbyStore.getState().rematchContext).toBeNull();
    expect(useLobbyStore.getState().lastSetup?.botOpponent).toEqual(BOT_OPPONENT);
  });

  it('reports the server message when the new game is refused', async () => {
    const api = client({ createGame: vi.fn().mockRejectedValue(new Error('This server has no trained bot model.')) });

    const outcome = await startRematch(api, FINISHED);

    expect(outcome).toEqual({ kind: 'failed', message: 'This server has no trained bot model.' });
    expect(api.offerRematch).not.toHaveBeenCalled();
  });
});
