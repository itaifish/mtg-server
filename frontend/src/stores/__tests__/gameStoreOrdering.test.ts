import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { STALE_STATE_MESSAGE_PREFIX, StaleStateError, useGameStore } from '../gameStore';
import { ApiError } from '../../api/client';
import type { MtgApiClient } from '../../api/client';
import type { GetGameStateResponse, GetLegalActionsResponse } from '../../types/api';
import { GameStatus, LegalActionType } from '../../types/enums';
import { createPassPriority } from '../../types/actions';

const GAME_ID = 'g1';
const OTHER_GAME_ID = 'g2';
const PLAYER_ID = 'p1';
const OLD_COUNT = 10;
const NEW_COUNT = 11;
const BAD_REQUEST = 400;
const SEAT = { gameId: GAME_ID, playerId: PLAYER_ID };

function stateAt(actionCount: number, gameId = GAME_ID): GetGameStateResponse {
  return { gameId, status: GameStatus.IN_PROGRESS, players: [], turnNumber: 1, actionCount };
}

function actionsAt(actionCount: number, gameId = GAME_ID): GetLegalActionsResponse {
  return { gameId, actionCount, actions: [{ actionType: LegalActionType.PASS_PRIORITY }] };
}

function mockClient(overrides: Partial<MtgApiClient> = {}): MtgApiClient {
  return {
    getGameState: vi.fn().mockResolvedValue(stateAt(NEW_COUNT)),
    getLegalActions: vi.fn().mockResolvedValue(actionsAt(NEW_COUNT)),
    submitAction: vi.fn().mockResolvedValue({ gameId: GAME_ID, actionCount: NEW_COUNT, status: GameStatus.IN_PROGRESS }),
    ...overrides,
  } as unknown as MtgApiClient;
}

describe('gameStore response ordering', () => {
  beforeEach(() => useGameStore.getState().reset());
  afterEach(() => useGameStore.getState().reset());

  it('drops a game state older than the one it shows', async () => {
    useGameStore.setState({ gameState: stateAt(NEW_COUNT), gameStateSeat: SEAT });
    const client = mockClient({ getGameState: vi.fn().mockResolvedValue(stateAt(OLD_COUNT)) });

    await useGameStore.getState().fetchGameState(client, GAME_ID, PLAYER_ID);

    expect(useGameStore.getState().gameState?.actionCount).toBe(NEW_COUNT);
    expect(useGameStore.getState().isLoading).toBe(false);
  });

  it('takes a lower action count from another game', async () => {
    useGameStore.setState({ gameState: stateAt(NEW_COUNT), gameStateSeat: SEAT });
    const client = mockClient({ getGameState: vi.fn().mockResolvedValue(stateAt(OLD_COUNT, OTHER_GAME_ID)) });

    await useGameStore.getState().fetchGameState(client, OTHER_GAME_ID, PLAYER_ID);

    expect(useGameStore.getState().gameState?.gameId).toBe(OTHER_GAME_ID);
  });

  it('tags legal actions with the action count the server computed them on', async () => {
    useGameStore.setState({ gameState: stateAt(OLD_COUNT), gameStateSeat: SEAT });
    const client = mockClient();

    await useGameStore.getState().fetchLegalActions(client, GAME_ID, PLAYER_ID);

    expect(useGameStore.getState().legalActionsActionCount).toBe(NEW_COUNT);
  });

  it('drops legal actions older than the state it shows', async () => {
    useGameStore.setState({ gameState: stateAt(NEW_COUNT), gameStateSeat: SEAT, legalActions: [], legalActionsActionCount: null });
    const client = mockClient({ getLegalActions: vi.fn().mockResolvedValue(actionsAt(OLD_COUNT)) });

    await useGameStore.getState().fetchLegalActions(client, GAME_ID, PLAYER_ID);

    expect(useGameStore.getState().legalActions).toEqual([]);
    expect(useGameStore.getState().legalActionsActionCount).toBeNull();
  });

  it('drops legal actions older than the ones it holds', async () => {
    const newer = actionsAt(NEW_COUNT + 1);
    useGameStore.setState({ gameState: stateAt(NEW_COUNT), legalActions: newer.actions, legalActionsActionCount: newer.actionCount, legalActionsSeat: SEAT });
    const client = mockClient({ getLegalActions: vi.fn().mockResolvedValue(actionsAt(NEW_COUNT)) });

    await useGameStore.getState().fetchLegalActions(client, GAME_ID, PLAYER_ID);

    expect(useGameStore.getState().legalActionsActionCount).toBe(NEW_COUNT + 1);
  });
});

describe('gameStore expected action count', () => {
  beforeEach(() => useGameStore.getState().reset());
  afterEach(() => useGameStore.getState().reset());

  it('sends the expected action count with the action', async () => {
    const client = mockClient();

    await useGameStore.getState().submitAction(client, GAME_ID, PLAYER_ID, createPassPriority(), undefined, OLD_COUNT);

    expect(client.submitAction).toHaveBeenCalledWith({
      gameId: GAME_ID,
      playerId: PLAYER_ID,
      action: createPassPriority(),
      holdPriority: undefined,
      expectedActionCount: OLD_COUNT,
    });
  });

  it('refreshes without an error when the server reports a stale state', async () => {
    const stale = new ApiError(BAD_REQUEST, `${STALE_STATE_MESSAGE_PREFIX}: expected ${OLD_COUNT}`, 'IllegalActionError');
    const client = mockClient({ submitAction: vi.fn().mockRejectedValue(stale) });

    await expect(
      useGameStore.getState().submitAction(client, GAME_ID, PLAYER_ID, createPassPriority(), undefined, OLD_COUNT),
    ).rejects.toBeInstanceOf(StaleStateError);

    expect(useGameStore.getState().error).toBeNull();
    expect(useGameStore.getState().isSubmitting).toBe(false);
    expect(client.getGameState).toHaveBeenCalledTimes(1);
    expect(client.getLegalActions).toHaveBeenCalledTimes(1);
    expect(useGameStore.getState().gameState?.actionCount).toBe(NEW_COUNT);
  });

  it('still reports other illegal actions as errors', async () => {
    const illegal = new ApiError(BAD_REQUEST, 'not your priority', 'IllegalActionError');
    const client = mockClient({ submitAction: vi.fn().mockRejectedValue(illegal) });

    await expect(
      useGameStore.getState().submitAction(client, GAME_ID, PLAYER_ID, createPassPriority(), undefined, OLD_COUNT),
    ).rejects.toBe(illegal);

    expect(useGameStore.getState().error).toBe('not your priority');
    expect(client.getGameState).not.toHaveBeenCalled();
  });
});
