import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { CastingOverlay } from '../CastingOverlay';
import { useGameStore } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameStatus, LegalActionType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { ManaPoolInfo } from '@/types/models';

const mockActivateManaAbility = vi.fn();
const mockActivateAbility = vi.fn();
const mockCastSpell = vi.fn();

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({
    activateManaAbility: mockActivateManaAbility,
    activateAbility: mockActivateAbility,
    castSpell: mockCastSpell,
    isLoading: false,
    error: null,
  }),
}));

vi.mock('../useCardOracle', () => ({
  useCardOracle: () => ({ data: null, loading: false }),
}));

const MOUNTAIN_ID = 10;
const STRAND_ID = 20;
const FETCH_ABILITY = 1;

function pool(red: number): ManaPoolInfo {
  return {
    white: { unrestricted: 0 },
    blue: { unrestricted: 0 },
    black: { unrestricted: 0 },
    red: { unrestricted: red },
    green: { unrestricted: 0 },
    colorless: { unrestricted: 0 },
  };
}

const STATE: GetGameStateResponse = {
  gameId: 'g1',
  status: GameStatus.IN_PROGRESS,
  players: [
    { playerId: 'p1', name: 'Alice', lifeTotal: 20, ready: true, handSize: 1, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0, manaPool: pool(0) },
  ],
  turnNumber: 1,
  actionCount: 0,
  priorityPlayerId: 'p1',
  activePlayerId: 'p1',
};

describe('CastingOverlay pay automatically', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ playerId: 'p1', gameId: 'g1' });
    useGameStore.setState({
      gameState: STATE,
      legalActions: [
        { actionType: LegalActionType.ACTIVATE_MANA_ABILITY, objectId: MOUNTAIN_ID, abilityIndex: 0, manaProduced: pool(1) },
      ],
    });
  });

  it('taps a land for this one cast when asked', async () => {
    useUiStore.setState({ pendingCast: { objectId: 1, cardName: 'Lightning Bolt', manaValue: 1, manaCost: ['{R}'] } });
    render(<CastingOverlay />);

    await userEvent.click(screen.getByRole('button', { name: 'Pay automatically' }));

    await waitFor(() => expect(mockActivateManaAbility).toHaveBeenCalledWith(MOUNTAIN_ID, 0));
    expect(useUiStore.getState().autoTapLands).toBe(false);
  });

  it('activates an ability with no mana cost through the ability action', async () => {
    useUiStore.setState({
      pendingCast: { objectId: STRAND_ID, cardName: 'Flooded Strand', manaValue: 0, manaCost: [], abilityIndex: FETCH_ABILITY, abilityDescription: 'Search library' },
    });
    render(<CastingOverlay />);

    expect(screen.getByText('Activating Flooded Strand: Search library')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Activate' }));

    await waitFor(() => expect(mockActivateAbility).toHaveBeenCalledWith(STRAND_ID, FETCH_ABILITY, [], undefined));
    expect(mockCastSpell).not.toHaveBeenCalled();
  });
});
