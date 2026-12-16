import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { MtgApiClient } from '../../api/client';
import type { GetGameStateResponse, GetLegalActionsResponse } from '../../types/api';
import { GameStatus } from '../../types/enums';
import type { LegalAction } from '../../types/models';
import { useGameStore } from '../gameStore';

const ACTION_COUNT = 5;
const NEXT_COUNT = 6;
const SEAT = { gameId: 'g1', playerId: 'p1' };

function state(actionCount = ACTION_COUNT): GetGameStateResponse {
  return {
    gameId: 'g1',
    status: GameStatus.IN_PROGRESS,
    players: [
      {
        playerId: 'p1',
        name: 'Alice',
        lifeTotal: 20,
        ready: true,
        handSize: 7,
        librarySize: 53,
        poisonCounters: 0,
        mulliganCount: 0,
        hasKept: false,
        energy: 0,
      },
    ],
    turnNumber: 1,
    actionCount,
    priorityPlayerId: 'p1',
  };
}

function clientWith(overrides: Partial<MtgApiClient>): MtgApiClient {
  return {
    getGameState: vi.fn(),
    getLegalActions: vi.fn(),
    ...overrides,
  } as unknown as MtgApiClient;
}

const actions: LegalAction[] = [{ actionType: 'PASS_PRIORITY' } as LegalAction];

describe('gameStore conditional polling', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
  });

  it('asks only for changes after the action count it holds', async () => {
    useGameStore.setState({ gameState: state(), gameStateSeat: SEAT });
    const client = clientWith({
      getGameState: vi.fn().mockResolvedValue(state()),
    });

    await useGameStore.getState().fetchGameState(client, 'g1', 'p1');

    expect(client.getGameState).toHaveBeenCalledWith({
      gameId: 'g1',
      playerId: 'p1',
      knownActionCount: ACTION_COUNT,
    });
  });

  it('keeps the state and refreshes the clock on a not-modified answer', async () => {
    const held = state();
    useGameStore.setState({ gameState: held, gameStateSeat: SEAT });
    const clock = {
      players: [{ playerId: 'p1', remainingMillis: 590_000 }],
      runningPlayerId: 'p1',
    };
    const client = clientWith({
      getGameState: vi.fn().mockResolvedValue({
        gameId: 'g1',
        status: GameStatus.IN_PROGRESS,
        players: [],
        turnNumber: 1,
        actionCount: ACTION_COUNT,
        notModified: true,
        clock,
      }),
    });

    await useGameStore.getState().fetchGameState(client, 'g1', 'p1');

    const stored = useGameStore.getState().gameState;
    expect(stored?.players).toEqual(held.players);
    expect(stored?.actionCount).toBe(held.actionCount);
    expect(stored?.clock).toEqual(clock);
  });

  it('keeps the actions and the pending decision on a not-modified answer', async () => {
    const pendingDecision = { playerId: 'p1', prompt: 'Choose', decision: { yesNo: {} } };
    useGameStore.setState({
      legalActions: actions,
      legalActionsActionCount: ACTION_COUNT,
      gameState: state(),
      gameStateSeat: SEAT,
      legalActionsSeat: SEAT,
    });
    const response: GetLegalActionsResponse = {
      gameId: 'g1',
      actions: [],
      actionCount: ACTION_COUNT,
      notModified: true,
    };
    const client = clientWith({
      getLegalActions: vi.fn().mockResolvedValue(response),
    });

    await useGameStore.getState().fetchLegalActions(client, 'g1', 'p1');

    expect(client.getLegalActions).toHaveBeenCalledWith({
      gameId: 'g1',
      playerId: 'p1',
      knownActionCount: ACTION_COUNT,
    });
    expect(useGameStore.getState().legalActions).toEqual(actions);
    expect(useGameStore.getState().legalActionsActionCount).toBe(ACTION_COUNT);
    expect(pendingDecision.playerId).toBe('p1');
  });

  it('takes new actions when the game moved on', async () => {
    useGameStore.setState({
      legalActions: [],
      legalActionsActionCount: ACTION_COUNT,
      gameState: state(),
      gameStateSeat: SEAT,
      legalActionsSeat: SEAT,
    });
    const response: GetLegalActionsResponse = {
      gameId: 'g1',
      actions,
      actionCount: NEXT_COUNT,
    };
    const client = clientWith({
      getLegalActions: vi.fn().mockResolvedValue(response),
    });

    await useGameStore.getState().fetchLegalActions(client, 'g1', 'p1');

    expect(useGameStore.getState().legalActions).toEqual(actions);
    expect(useGameStore.getState().legalActionsActionCount).toBe(NEXT_COUNT);
  });

  it('does not send a known count for a game that has not started', async () => {
    useGameStore.setState({ gameState: { ...state(), status: GameStatus.MULLIGAN } });
    const client = clientWith({
      getGameState: vi.fn().mockResolvedValue(state()),
    });

    await useGameStore.getState().fetchGameState(client, 'g1', 'p1');

    expect(client.getGameState).toHaveBeenCalledWith({ gameId: 'g1', playerId: 'p1' });
  });
});
