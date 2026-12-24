import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ApiError } from '@/api/client';
import type { MtgApiClient } from '@/api/client';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameFormat } from '@/types/enums';
import { startRematch } from '../rematch';

const BOT_GAME = 'game-1';
const JOINED_LOBBY = 'lobby-2';
const REMATCH_LOBBY = 'lobby-3';
const PLAYER_NAME = 'Alice';
const JOINED_SEAT = 'p2';
const REMATCH_SEAT = 'p3';
const BOT_GAME_NAME = 'Against the bot';
const REMATCH_NAME = 'Against the bot (rematch lobby-2)';
const BOT_GAME_DECK = [{ cardName: 'Mountain', count: 60 }];
const JOIN_DECK = [{ cardName: 'Forest', count: 60 }];
const BOT_OPPONENT = { decklist: [{ cardName: 'Island', count: 60 }], sideboard: [] };
const noWait = () => Promise.resolve();

type Offer = { gameId: string; playerId: string; rematchGameId?: string };

/** The server records no lobby until this player offers one. */
function offerRematch() {
  return vi.fn((request: Offer) => Promise.resolve({ rematchGameId: request.rematchGameId }));
}

function client(): MtgApiClient {
  return {
    getMatch: vi.fn().mockRejectedValue(new ApiError(404, 'no match', 'NotFoundError')),
    offerRematch: offerRematch(),
    createGame: vi.fn().mockResolvedValue({ gameId: REMATCH_LOBBY, playerId: REMATCH_SEAT, playerToken: 't' }),
    joinGame: vi.fn().mockResolvedValue({ playerId: JOINED_SEAT, playerToken: 't' }),
    leaveGame: vi.fn().mockResolvedValue({}),
  } as unknown as MtgApiClient;
}

describe('a rematch after a bot game and then a game against a person', () => {
  beforeEach(() => {
    localStorage.clear();
    sessionStorage.clear();
    useLobbyStore.getState().reset();
    useLobbyStore.setState({
      gameId: BOT_GAME,
      playerId: 'p1',
      playerName: PLAYER_NAME,
      lastSetup: {
        format: GameFormat.MODERN,
        gameName: BOT_GAME_NAME,
        decklist: BOT_GAME_DECK,
        sideboard: [],
        botOpponent: BOT_OPPONENT,
      },
    });
  });

  it('offers a lobby to the person and seats no bot when the joined lobby was not listed', async () => {
    const api = client();
    await useLobbyStore.getState().joinGame(api, JOINED_LOBBY, PLAYER_NAME, JOIN_DECK);

    expect(useLobbyStore.getState().lastSetup).toMatchObject({ gameName: BOT_GAME_NAME, decklist: JOIN_DECK });
    expect(useLobbyStore.getState().lastSetup?.botOpponent).toBeUndefined();

    const outcome = await startRematch(api, JOINED_LOBBY, noWait);

    expect(outcome).toEqual({ kind: 'created', gameId: REMATCH_LOBBY });
    expect(api.createGame).toHaveBeenCalledWith(expect.objectContaining({ gameName: REMATCH_NAME, decklist: JOIN_DECK }));
    expect(api.createGame).not.toHaveBeenCalledWith(expect.objectContaining({ botOpponent: BOT_OPPONENT }));
    expect(api.offerRematch).toHaveBeenCalledWith({
      gameId: JOINED_LOBBY,
      playerId: JOINED_SEAT,
      rematchGameId: REMATCH_LOBBY,
      lobbyPlayerId: REMATCH_SEAT,
    });
  });
});
