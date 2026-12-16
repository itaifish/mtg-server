import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { MtgApiClient } from '../../api/client';
import type {
  CardInfo,
  GetGameStateRequest,
  GetGameStateResponse,
  GetLegalActionsRequest,
  GetLegalActionsResponse,
} from '../../types/api';
import { GameStatus, LegalActionType } from '../../types/enums';
import { useGameStore } from '../gameStore';

const FIRST_GAME = 'g1';
const SECOND_GAME = 'g2';
const ALICE = 'p1';
const BOB = 'p2';
const LONG_GAME_COUNT = 40;
const SHARED_COUNT = 3;
const POLL_MS = 1000;

const ALICE_CARD = { objectId: 1, name: 'Lightning Bolt' } as CardInfo;
const BOB_CARD = { objectId: 2, name: 'Thought-Knot Seer' } as CardInfo;
const HAND_BY_PLAYER: Record<string, CardInfo[]> = { [ALICE]: [ALICE_CARD], [BOB]: [BOB_CARD] };

function stateAt(gameId: string, actionCount: number, viewer?: string): GetGameStateResponse {
  return {
    gameId,
    status: GameStatus.IN_PROGRESS,
    players: [],
    turnNumber: 1,
    actionCount,
    priorityPlayerId: BOB,
    hand: viewer ? HAND_BY_PLAYER[viewer] : undefined,
  };
}

function notModifiedAt(gameId: string, actionCount: number): GetGameStateResponse {
  return { gameId, status: GameStatus.IN_PROGRESS, players: [], turnNumber: 1, actionCount, notModified: true };
}

function actionsFor(gameId: string, actionCount: number, playerId: string): GetLegalActionsResponse {
  const actionType = playerId === BOB ? LegalActionType.PASS_PRIORITY : LegalActionType.CONCEDE;
  return { gameId, actionCount, actions: [{ actionType }] };
}

/** Answers like the server: a request that names the current action count gets the short answer. */
function serverAt(counts: Record<string, number>): MtgApiClient {
  return {
    getGameState: vi.fn(async ({ gameId, playerId, knownActionCount }: GetGameStateRequest) =>
      knownActionCount === counts[gameId]
        ? notModifiedAt(gameId, counts[gameId])
        : stateAt(gameId, counts[gameId], playerId)),
    getLegalActions: vi.fn(async ({ gameId, playerId, knownActionCount }: GetLegalActionsRequest) =>
      knownActionCount === counts[gameId]
        ? { gameId, actionCount: counts[gameId], actions: [], notModified: true }
        : actionsFor(gameId, counts[gameId], playerId)),
  } as unknown as MtgApiClient;
}

async function holdSeat(gameId: string, playerId: string, actionCount: number) {
  await useGameStore.getState().fetchGameState(serverAt({ [gameId]: actionCount }), gameId, playerId);
  await useGameStore.getState().fetchLegalActions(serverAt({ [gameId]: actionCount }), gameId, playerId);
}

describe('gameStore across games and seats', () => {
  beforeEach(() => useGameStore.getState().reset());
  afterEach(() => {
    useGameStore.getState().reset();
    vi.useRealTimers();
  });

  it('takes the legal actions of a new game whose action count is below the last game', async () => {
    await holdSeat(FIRST_GAME, BOB, LONG_GAME_COUNT);
    const client = serverAt({ [SECOND_GAME]: SHARED_COUNT });

    await useGameStore.getState().fetchGameState(client, SECOND_GAME, BOB);
    await useGameStore.getState().fetchLegalActions(client, SECOND_GAME, BOB);

    expect(client.getLegalActions).toHaveBeenCalledWith({ gameId: SECOND_GAME, playerId: BOB });
    const { legalActions, legalActionsActionCount } = useGameStore.getState();
    expect(legalActionsActionCount).toBe(SHARED_COUNT);
    expect(legalActions).toEqual(actionsFor(SECOND_GAME, SHARED_COUNT, BOB).actions);
  });

  it('asks a new game for its full state even at the action count of the last game', async () => {
    await holdSeat(FIRST_GAME, BOB, SHARED_COUNT);
    const client = serverAt({ [SECOND_GAME]: SHARED_COUNT });

    await useGameStore.getState().fetchGameState(client, SECOND_GAME, BOB);

    expect(client.getGameState).toHaveBeenCalledWith({ gameId: SECOND_GAME, playerId: BOB });
    expect(useGameStore.getState().gameState?.gameId).toBe(SECOND_GAME);
  });

  it('never shows the hand or the legal actions of the player who sat here before', async () => {
    await holdSeat(FIRST_GAME, ALICE, SHARED_COUNT);
    const client = serverAt({ [FIRST_GAME]: SHARED_COUNT });

    await useGameStore.getState().fetchGameState(client, FIRST_GAME, BOB);
    await useGameStore.getState().fetchLegalActions(client, FIRST_GAME, BOB);

    const { gameState, legalActions } = useGameStore.getState();
    expect(gameState?.hand).toEqual([BOB_CARD]);
    expect(legalActions).toEqual(actionsFor(FIRST_GAME, SHARED_COUNT, BOB).actions);
  });

  it('drops a poll of the last game that resolves after the new game answered', async () => {
    await holdSeat(FIRST_GAME, BOB, LONG_GAME_COUNT);
    let answerFirstGame: (state: GetGameStateResponse) => void = () => {};
    const slowFirstGame = serverAt({ [SECOND_GAME]: SHARED_COUNT });
    vi.mocked(slowFirstGame.getGameState).mockImplementationOnce(
      () => new Promise((resolve) => { answerFirstGame = resolve; }),
    );

    const firstGamePoll = useGameStore.getState().fetchGameState(slowFirstGame, FIRST_GAME, BOB);
    await useGameStore.getState().fetchGameState(slowFirstGame, SECOND_GAME, BOB);
    answerFirstGame(stateAt(FIRST_GAME, LONG_GAME_COUNT + 1, BOB));
    await firstGamePoll;

    expect(useGameStore.getState().gameState?.gameId).toBe(SECOND_GAME);
  });

  it('shows the priority of a new game on the first polls after a long game', async () => {
    vi.useFakeTimers();
    await holdSeat(FIRST_GAME, BOB, LONG_GAME_COUNT);
    const client = serverAt({ [SECOND_GAME]: SHARED_COUNT });

    useGameStore.getState().startPolling(client, SECOND_GAME, BOB, POLL_MS);
    await vi.advanceTimersByTimeAsync(POLL_MS);
    useGameStore.getState().stopPolling();

    const { gameState, legalActionsActionCount } = useGameStore.getState();
    expect(gameState?.priorityPlayerId).toBe(BOB);
    expect(legalActionsActionCount).toBe(gameState?.actionCount);
  });

  it('switches to another seat of the same game in the same tab at an equal action count', async () => {
    vi.useFakeTimers();
    await holdSeat(FIRST_GAME, ALICE, SHARED_COUNT);
    const client = serverAt({ [FIRST_GAME]: SHARED_COUNT });

    useGameStore.getState().startPolling(client, FIRST_GAME, BOB, POLL_MS);
    expect(useGameStore.getState().gameState).toBeNull();
    expect(useGameStore.getState().legalActions).toEqual([]);
    await vi.advanceTimersByTimeAsync(POLL_MS);
    useGameStore.getState().stopPolling();

    expect(client.getGameState).toHaveBeenCalledWith({ gameId: FIRST_GAME, playerId: BOB });
    expect(client.getLegalActions).toHaveBeenCalledWith({ gameId: FIRST_GAME, playerId: BOB });
    const { gameState, legalActions } = useGameStore.getState();
    expect(gameState?.hand).toEqual([BOB_CARD]);
    expect(legalActions).toEqual(actionsFor(FIRST_GAME, SHARED_COUNT, BOB).actions);
  });

  it('switches to another game in the same tab at an equal action count', async () => {
    vi.useFakeTimers();
    await holdSeat(FIRST_GAME, BOB, SHARED_COUNT);
    const client = serverAt({ [SECOND_GAME]: SHARED_COUNT });

    useGameStore.getState().startPolling(client, SECOND_GAME, BOB, POLL_MS);
    expect(useGameStore.getState().gameState).toBeNull();
    await vi.advanceTimersByTimeAsync(POLL_MS);
    useGameStore.getState().stopPolling();

    expect(client.getGameState).toHaveBeenCalledWith({ gameId: SECOND_GAME, playerId: BOB });
    expect(useGameStore.getState().gameState?.gameId).toBe(SECOND_GAME);
    expect(useGameStore.getState().legalActionsActionCount).toBe(SHARED_COUNT);
  });

  it('switches from a seat to the spectator view at an equal action count', async () => {
    vi.useFakeTimers();
    await holdSeat(FIRST_GAME, ALICE, SHARED_COUNT);
    const client = serverAt({ [FIRST_GAME]: SHARED_COUNT });

    useGameStore.getState().startSpectating(client, FIRST_GAME, POLL_MS);
    await vi.advanceTimersByTimeAsync(0);
    useGameStore.getState().stopPolling();

    expect(client.getGameState).toHaveBeenCalledWith({ gameId: FIRST_GAME, playerId: undefined });
    const { gameState, legalActions } = useGameStore.getState();
    expect(gameState?.hand).toBeUndefined();
    expect(legalActions).toEqual([]);
  });
});
