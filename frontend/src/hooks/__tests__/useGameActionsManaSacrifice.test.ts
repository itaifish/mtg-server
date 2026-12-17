import { beforeEach, describe, expect, it, vi } from 'vitest';
import { act, renderHook } from '@testing-library/react';
import { useGameActions } from '../useGameActions';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import type { MtgApiClient } from '@/api/client';
import type { ActionInput } from '@/types/actions';
import {
  FOOD_A, FOOD_ABILITY_INDEX, FOOD_B, FOREST_A, forest, goose, GOOSE_A, GOOSE_MANA_INDEX, TWO_GENERIC,
} from '@/utils/__tests__/gooseFoodFixtures';

const GAME_ID = 'g1';
const PLAYER_ID = 'p1';
const SPELL_ID = 1;
const mockSubmitAction = vi.fn();
const mockClient = {} as MtgApiClient;

vi.mock('@/api/hooks', () => ({
  useApiClient: () => mockClient,
}));

function sentAction(): ActionInput {
  return mockSubmitAction.mock.calls[0][3];
}

function payFor(objectId: number, abilityIndex?: number) {
  useUiStore.getState().startCasting({ objectId, cardName: 'Paid for', manaValue: 2, manaCost: TWO_GENERIC, abilityIndex });
}

describe('useGameActions activateManaAbility', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mockSubmitAction.mockResolvedValue(undefined);
    useLobbyStore.getState().reset();
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ gameId: GAME_ID, playerId: PLAYER_ID });
    useGameStore.setState({
      submitAction: mockSubmitAction,
      legalActions: [forest(FOREST_A), goose(GOOSE_A, [FOOD_A, FOOD_B])],
    });
  });

  it('sends only the ability when nothing is being paid for', async () => {
    const { result } = renderHook(() => useGameActions());
    await act(() => result.current.activateManaAbility(GOOSE_A, GOOSE_MANA_INDEX));

    expect(sentAction()).toEqual({ activateManaAbility: { objectId: GOOSE_A, abilityIndex: GOOSE_MANA_INDEX } });
    expect(sentAction()).not.toHaveProperty('activateManaAbility.payingFor');
    expect(sentAction()).not.toHaveProperty('activateManaAbility.chosenPermanent');
  });

  it('sends the Food the player chose when nothing is being paid for', async () => {
    const { result } = renderHook(() => useGameActions());
    await act(() => result.current.activateManaAbility(GOOSE_A, GOOSE_MANA_INDEX, FOOD_B));

    expect(sentAction()).toEqual({
      activateManaAbility: { objectId: GOOSE_A, abilityIndex: GOOSE_MANA_INDEX, chosenPermanent: FOOD_B },
    });
  });

  it('names the Food being activated and sacrifices the other Food', async () => {
    payFor(FOOD_A, FOOD_ABILITY_INDEX);
    const { result } = renderHook(() => useGameActions());
    await act(() => result.current.activateManaAbility(GOOSE_A, GOOSE_MANA_INDEX));

    expect(sentAction()).toEqual({
      activateManaAbility: {
        objectId: GOOSE_A, abilityIndex: GOOSE_MANA_INDEX, payingFor: FOOD_A, chosenPermanent: FOOD_B,
      },
    });
  });

  it('sends the permanent the caller chose', async () => {
    payFor(SPELL_ID);
    const { result } = renderHook(() => useGameActions());
    await act(() => result.current.activateManaAbility(GOOSE_A, GOOSE_MANA_INDEX, FOOD_B));

    expect(sentAction()).toEqual({
      activateManaAbility: {
        objectId: GOOSE_A, abilityIndex: GOOSE_MANA_INDEX, payingFor: SPELL_ID, chosenPermanent: FOOD_B,
      },
    });
  });

  it('names the spell being cast when a land is tapped for it', async () => {
    payFor(SPELL_ID);
    const { result } = renderHook(() => useGameActions());
    await act(() => result.current.activateManaAbility(FOREST_A, 0));

    expect(sentAction()).toEqual({ activateManaAbility: { objectId: FOREST_A, abilityIndex: 0, payingFor: SPELL_ID } });
  });
});
