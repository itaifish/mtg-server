import { beforeEach, describe, expect, it, vi } from 'vitest';
import { forgetAllPlayerTokens, rememberPlayerToken, playerTokenFor } from '../../api/playerTokens';
import { useGameStore } from '../gameStore';
import { useToastStore } from '../toastStore';
import type { MtgApiClient } from '../../api/client';
import type { GetGameStateResponse } from '../../types/api';
import { GameStatus } from '../../types/enums';
import { createConcede, createPassPriority } from '../../types/actions';

const GAME_ID = 'game-1';
const PLAYER_ID = 'player-1';
const TOKEN = 'secret-1';

function gameState(status: GameStatus): GetGameStateResponse {
  return {
    gameId: GAME_ID,
    status,
    players: [],
    turnNumber: 1,
    actionCount: 1,
  };
}

function mockClient(overrides: Partial<MtgApiClient> = {}): MtgApiClient {
  return {
    submitAction: vi.fn().mockResolvedValue({ gameId: GAME_ID, actionCount: 1, status: GameStatus.IN_PROGRESS }),
    getGameState: vi.fn().mockResolvedValue(gameState(GameStatus.IN_PROGRESS)),
    getLegalActions: vi.fn().mockResolvedValue({ gameId: GAME_ID, actions: [] }),
    ...overrides,
  } as unknown as MtgApiClient;
}

describe('gameStore errors and seats', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    useToastStore.getState().clear();
    forgetAllPlayerTokens();
    sessionStorage.clear();
  });

  it('rethrows a refused action after recording it', async () => {
    const client = mockClient({
      submitAction: vi.fn().mockRejectedValue(new Error('Not enough mana')),
    });

    await expect(
      useGameStore.getState().submitAction(client, GAME_ID, PLAYER_ID, createPassPriority()),
    ).rejects.toThrow('Not enough mana');

    expect(useGameStore.getState().error).toBe('Not enough mana');
    expect(useGameStore.getState().isSubmitting).toBe(false);
  });

  it('shows a failed action in the toast store', async () => {
    const client = mockClient({
      submitAction: vi.fn().mockRejectedValue(new Error('Not enough mana')),
    });

    await expect(
      useGameStore.getState().submitAction(client, GAME_ID, PLAYER_ID, createPassPriority()),
    ).rejects.toThrow();

    expect(useToastStore.getState().toasts.map((toast) => toast.message)).toEqual(['Not enough mana']);
  });

  it('keeps the player token when the game finished, since a match needs it for the next game', async () => {
    rememberPlayerToken(GAME_ID, PLAYER_ID, TOKEN);
    const client = mockClient({
      getGameState: vi.fn().mockResolvedValue(gameState(GameStatus.FINISHED)),
    });

    await useGameStore.getState().submitAction(client, GAME_ID, PLAYER_ID, createPassPriority());

    expect(playerTokenFor(GAME_ID, PLAYER_ID)).toBe(TOKEN);
    expect(useGameStore.getState().pollingInterval).toBeNull();
  });

  it('keeps the player token after conceding', async () => {
    rememberPlayerToken(GAME_ID, PLAYER_ID, TOKEN);
    const client = mockClient();

    await useGameStore.getState().submitAction(client, GAME_ID, PLAYER_ID, createConcede());

    expect(playerTokenFor(GAME_ID, PLAYER_ID)).toBe(TOKEN);
  });
});
