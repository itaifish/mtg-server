import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, waitFor } from '@testing-library/react';
import { CastingOverlay } from '../CastingOverlay';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import { GameStatus, LegalActionType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction, ManaPoolInfo } from '@/types/models';
import {
  eatFood, EMPTY, FOOD_A, FOOD_ABILITY_INDEX, FOOD_B, FOREST_A, forest, goose, GOOSE_A, GOOSE_MANA_INDEX, permanent,
  PLAYER, pool,
} from '@/utils/__tests__/gooseFoodFixtures';

const activateAbility = vi.fn();
const activateManaAbility = vi.fn();

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({
    castSpell: vi.fn(),
    activateAbility,
    activateManaAbility,
    isLoading: false,
    error: null,
  }),
}));
vi.mock('../useCardOracle', () => ({ useCardOracle: () => ({ data: null, loading: false }) }));

const GAME_ID = 'g1';
const AUTO_TAP_BLOCKED = /Auto-tap cannot cover this cost/;
const FOOD_TYPES = ['Artifact'];

function state(manaPool: ManaPoolInfo, actionCount: number, foods: number[]): GetGameStateResponse {
  return {
    gameId: GAME_ID,
    status: GameStatus.IN_PROGRESS,
    players: [{
      playerId: PLAYER, name: 'Alice', lifeTotal: 20, ready: true, handSize: 0, librarySize: 50,
      poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0, manaPool,
    }],
    turnNumber: 2,
    actionCount,
    priorityPlayerId: PLAYER,
    activePlayerId: PLAYER,
    hand: [],
    battlefield: [
      permanent(FOREST_A, 'Forest', ['Land']),
      permanent(GOOSE_A, 'Gilded Goose', ['Creature']),
      ...foods.map((food) => permanent(food, 'Food', FOOD_TYPES)),
    ],
  };
}

/** Taps the permanent as the server does: one green mana more, and its mana abilities are gone. */
function tapOnServer(objectId: number): Promise<void> {
  const { gameState, legalActions } = useGameStore.getState();
  const player = gameState!.players[0];
  const green = player.manaPool!.green.unrestricted + 1;
  useGameStore.setState({
    gameState: {
      ...gameState!,
      actionCount: gameState!.actionCount + 1,
      players: [{ ...player, manaPool: pool({ green }) }],
    },
    legalActions: legalActions.filter((action) =>
      action.actionType !== LegalActionType.ACTIVATE_MANA_ABILITY || action.objectId !== objectId),
  });
  return Promise.resolve();
}

function activateFoodA(foods: number[], actions: LegalAction[]) {
  const food = eatFood(FOOD_A);
  useGameStore.setState({ gameState: state(EMPTY, 0, foods), legalActions: [...actions, food] });
  useUiStore.setState({
    autoTapLands: true,
    pendingCast: {
      objectId: FOOD_A,
      cardName: 'Food',
      manaValue: 0,
      manaCost: food.manaCost,
      abilityIndex: FOOD_ABILITY_INDEX,
      abilityCosts: food.costs,
    },
  });
  render(<CastingOverlay />);
}

describe('CastingOverlay auto-tap for a Food with Gilded Goose in play', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    activateManaAbility.mockImplementation(tapOnServer);
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ gameId: GAME_ID, playerId: PLAYER });
  });

  it('does not pay for the only Food by sacrificing it to the Goose', async () => {
    activateFoodA([FOOD_A], [forest(FOREST_A), goose(GOOSE_A, [FOOD_A])]);

    expect(await screen.findByText(AUTO_TAP_BLOCKED)).toBeInTheDocument();
    expect(activateManaAbility).not.toHaveBeenCalled();
    expect(activateAbility).not.toHaveBeenCalled();
  });

  it('taps the land, then sacrifices the other Food to the Goose', async () => {
    activateFoodA([FOOD_A, FOOD_B], [forest(FOREST_A), goose(GOOSE_A, [FOOD_A, FOOD_B])]);

    await waitFor(() => expect(activateAbility).toHaveBeenCalledTimes(1));
    expect(activateManaAbility.mock.calls).toEqual([
      [FOREST_A, 0],
      [GOOSE_A, GOOSE_MANA_INDEX, FOOD_B],
    ]);
    expect(activateAbility.mock.calls[0].slice(0, 2)).toEqual([FOOD_A, FOOD_ABILITY_INDEX]);
  });
});
