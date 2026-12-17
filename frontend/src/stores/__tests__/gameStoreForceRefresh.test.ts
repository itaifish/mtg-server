import { beforeEach, describe, expect, it, vi } from 'vitest';
import { useGameStore } from '../gameStore';
import type { MtgApiClient } from '../../api/client';
import type { GetGameStateResponse } from '../../types/api';
import { GamePhase, GameStatus } from '../../types/enums';
import { createPassPriority } from '../../types/actions';

const PENDING_DECISION = {
  playerId: 'p1',
  prompt: 'Choose an object to pay Sacrifice a creature',
  decision: { chooseMode: { min: 1, max: 1, options: [{ label: 'Grizzly Bears' }] } },
  sourceName: 'Goblin Bombardment',
};

function state(actionCount: number, withDecision = false): GetGameStateResponse {
  return {
    gameId: 'g1',
    status: GameStatus.IN_PROGRESS,
    players: [],
    turnNumber: 2,
    actionCount,
    phase: GamePhase.PRECOMBAT_MAIN,
    ...(withDecision ? { pendingDecision: PENDING_DECISION } : {}),
  };
}

describe('gameStore refresh after an action', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
  });

  it('reads the state and legal actions unconditionally after the action', async () => {
    const first = state(5);
    const afterAction = state(5, true);
    const client = {
      getGameState: vi.fn().mockResolvedValueOnce(first).mockResolvedValue(afterAction),
      getLegalActions: vi.fn().mockResolvedValue({ gameId: 'g1', actionCount: 5, actions: [] }),
      submitAction: vi.fn().mockResolvedValue({ gameId: 'g1', actionCount: 5, status: GameStatus.IN_PROGRESS }),
    } as unknown as MtgApiClient;

    await useGameStore.getState().fetchGameState(client, 'g1', 'p1');
    await useGameStore.getState().fetchLegalActions(client, 'g1', 'p1');
    await useGameStore.getState().submitAction(client, 'g1', 'p1', createPassPriority());

    expect(client.getGameState).toHaveBeenLastCalledWith({ gameId: 'g1', playerId: 'p1' });
    expect(client.getLegalActions).toHaveBeenLastCalledWith({ gameId: 'g1', playerId: 'p1' });
    expect(useGameStore.getState().gameState?.pendingDecision).toEqual(PENDING_DECISION);
  });
});
