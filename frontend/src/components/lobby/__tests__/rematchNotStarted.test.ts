import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ApiError } from '@/api/client';
import type { MtgApiClient } from '@/api/client';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameFormat } from '@/types/enums';
import { REMATCH_TEXT, startRematch } from '../rematch';

const FINISHED = 'game-1';
const DECK = [{ cardName: 'Mountain', count: 60 }];
const BOT_OPPONENT = { decklist: [{ cardName: 'Island', count: 60 }], sideboard: [] };

function client(): MtgApiClient {
  return {
    getMatch: vi.fn().mockRejectedValue(new ApiError(404, 'no match', 'NotFoundError')),
    offerRematch: vi.fn(),
  } as unknown as MtgApiClient;
}

describe('startRematch when the new game is not created', () => {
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
      createGame: vi.fn().mockResolvedValue(null),
      error: null,
    });
  });

  it('says the rematch did not start when the store has no message', async () => {
    const outcome = await startRematch(client(), FINISHED);

    expect(outcome).toEqual({ kind: 'failed', message: REMATCH_TEXT.notStarted });
  });
});
