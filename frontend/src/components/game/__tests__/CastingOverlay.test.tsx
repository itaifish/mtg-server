import { StrictMode } from 'react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, waitFor } from '@testing-library/react';
import { CastingOverlay } from '../CastingOverlay';
import { useGameStore } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameStatus, LegalActionType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { ManaPoolInfo } from '@/types/models';

const mockActivateManaAbility = vi.fn();
const mockCastSpell = vi.fn();

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({
    activateManaAbility: mockActivateManaAbility,
    castSpell: mockCastSpell,
    isLoading: false,
    error: null,
  }),
}));

vi.mock('../useCardOracle', () => ({
  useCardOracle: () => ({ data: null, loading: false }),
}));

const emptyPool = (): ManaPoolInfo => ({
  white: { unrestricted: 0 },
  blue: { unrestricted: 0 },
  black: { unrestricted: 0 },
  red: { unrestricted: 0 },
  green: { unrestricted: 0 },
  colorless: { unrestricted: 0 },
});

function poolWith(overrides: Partial<Record<keyof ManaPoolInfo, number>>): ManaPoolInfo {
  const pool = emptyPool();
  for (const [key, amount] of Object.entries(overrides)) {
    pool[key as keyof ManaPoolInfo] = { unrestricted: amount ?? 0 };
  }
  return pool;
}

const baseState: GetGameStateResponse = {
  gameId: 'g1',
  status: GameStatus.IN_PROGRESS,
  players: [
    { playerId: 'p1', name: 'Alice', lifeTotal: 20, ready: true, handSize: 1, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0, manaPool: emptyPool() },
  ],
  turnNumber: 1,
  actionCount: 0,
  priorityPlayerId: 'p1',
  activePlayerId: 'p1',
};

describe('CastingOverlay auto-tap', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ playerId: 'p1', gameId: 'g1' });
    useGameStore.setState({ gameState: baseState });
    useUiStore.setState({
      pendingCast: { objectId: 1, cardName: 'Lightning Bolt', manaValue: 1, manaCost: ['{R}'] },
      autoTapLands: true,
    });
  });

  it('taps a source of the required color instead of the first land', async () => {
    useGameStore.setState({
      legalActions: [
        {
          actionType: LegalActionType.ACTIVATE_MANA_ABILITY,
          objectId: 10,
          abilityIndex: 0,
          manaProduced: poolWith({ green: 1 }),
        },
        {
          actionType: LegalActionType.ACTIVATE_MANA_ABILITY,
          objectId: 11,
          abilityIndex: 0,
          manaProduced: poolWith({ red: 1 }),
        },
      ],
    });

    render(<StrictMode><CastingOverlay /></StrictMode>);

    await waitFor(() => expect(mockActivateManaAbility).toHaveBeenCalledWith(11, 0));
    expect(mockActivateManaAbility).toHaveBeenCalledTimes(1);
    expect(mockActivateManaAbility).not.toHaveBeenCalledWith(10, 0);
  });

  it('casts without tapping when the pool already pays the cost', async () => {
    useGameStore.setState({
      gameState: {
        ...baseState,
        players: [{ ...baseState.players[0], manaPool: poolWith({ red: 1 }) }],
      },
      legalActions: [],
    });

    render(<CastingOverlay />);

    await waitFor(() => expect(mockCastSpell).toHaveBeenCalled());
    expect(mockActivateManaAbility).not.toHaveBeenCalled();
  });
});