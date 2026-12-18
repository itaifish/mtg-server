import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { CastingOverlay } from '../CastingOverlay';
import { useGameStore } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameStatus, LegalActionType, ManaType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction, ManaPoolInfo, OptionalCost } from '@/types/models';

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

const TRAINER_ID = 1;
const FIRST_ISLAND_ID = 10;
const OFFSPRING_INDEX = 0;
const MANA_COST_BLUE = 2;
const OFFSPRING_BLUE = 4;
const OFFSPRING: OptionalCost = {
  index: OFFSPRING_INDEX,
  label: 'Offspring',
  manaCost: ['{4}'],
  totalManaCost: ['{1}', '{U}', '{4}'],
};

function pool(blue: number): ManaPoolInfo {
  return {
    white: { unrestricted: 0 },
    blue: { unrestricted: blue },
    black: { unrestricted: 0 },
    red: { unrestricted: 0 },
    green: { unrestricted: 0 },
    colorless: { unrestricted: 0 },
  };
}

function state(blue: number): GetGameStateResponse {
  return {
    gameId: 'g1',
    status: GameStatus.IN_PROGRESS,
    players: [
      { playerId: 'p1', name: 'Alice', lifeTotal: 20, ready: true, handSize: 1, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0, manaPool: pool(blue) },
    ],
    turnNumber: 1,
    actionCount: 0,
    priorityPlayerId: 'p1',
    activePlayerId: 'p1',
  };
}

function islands(count: number): LegalAction[] {
  return Array.from({ length: count }, (_, index) => ({
    actionType: LegalActionType.ACTIVATE_MANA_ABILITY,
    objectId: FIRST_ISLAND_ID + index,
    abilityIndex: 0,
    manaProduced: pool(1),
  }));
}

function setUp(blueInPool: number, untappedIslands: number) {
  useGameStore.setState({
    gameState: state(blueInPool),
    legalActions: [
      { actionType: LegalActionType.CAST_SPELL, objectId: TRAINER_ID, manaCost: ['{1}', '{U}'], optionalCosts: [OFFSPRING] },
      ...islands(untappedIslands),
    ],
  });
  useUiStore.setState({
    pendingCast: { objectId: TRAINER_ID, cardName: 'Thundertrap Trainer', manaValue: 2, manaCost: ['{1}', '{U}'] },
  });
}

function blue(amount: number) {
  return { paidWith: Array.from({ length: amount }, () => ManaType.BLUE) };
}

describe('CastingOverlay optional additional costs', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ playerId: 'p1', gameId: 'g1' });
  });

  it('sends offspring chosen before payment with a payment for the whole total', async () => {
    setUp(MANA_COST_BLUE + OFFSPRING_BLUE, 0);
    render(<CastingOverlay />);

    await userEvent.click(screen.getByRole('button', { name: /Offspring/ }));
    expect(screen.getByRole('button', { name: /Offspring/ })).toHaveAttribute('aria-pressed', 'true');
    await userEvent.click(screen.getByRole('button', { name: 'Continue' }));
    expect(screen.getByText('Optional costs: Offspring')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Cast' }));

    await waitFor(() => expect(mockCastSpell).toHaveBeenCalledWith(
      TRAINER_ID,
      [blue(1), blue(1), blue(OFFSPRING_BLUE)],
      undefined,
      undefined,
      undefined,
      [OFFSPRING_INDEX],
    ));
  });

  it('sends an empty list when the player pays no optional cost', async () => {
    setUp(MANA_COST_BLUE, OFFSPRING_BLUE);
    render(<CastingOverlay />);

    await userEvent.click(screen.getByRole('button', { name: 'Continue' }));
    await userEvent.click(screen.getByRole('button', { name: 'Cast' }));

    await waitFor(() => expect(mockCastSpell).toHaveBeenCalledWith(
      TRAINER_ID,
      [blue(1), blue(1)],
      undefined,
      undefined,
      undefined,
      [],
    ));
    expect(mockActivateManaAbility).not.toHaveBeenCalled();
  });

  it('taps lands for the offspring mana when paying automatically', async () => {
    setUp(MANA_COST_BLUE, OFFSPRING_BLUE);
    render(<CastingOverlay />);

    await userEvent.click(screen.getByRole('button', { name: /Offspring/ }));
    await userEvent.click(screen.getByRole('button', { name: 'Continue' }));
    expect(screen.getByRole('button', { name: 'Cast' })).toBeDisabled();
    await userEvent.click(screen.getByRole('button', { name: 'Pay automatically' }));

    await waitFor(() => expect(mockActivateManaAbility).toHaveBeenCalledWith(expect.any(Number), 0));
    expect(mockCastSpell).not.toHaveBeenCalled();
  });

  it('does not offer offspring that the pool and the lands cannot pay', () => {
    setUp(MANA_COST_BLUE, 0);
    render(<CastingOverlay />);

    expect(screen.getByRole('button', { name: /Offspring/ })).toBeDisabled();
  });

  it('waits for the optional costs before tapping lands with auto-tap on', () => {
    setUp(0, MANA_COST_BLUE + OFFSPRING_BLUE);
    useUiStore.setState({ autoTapLands: true, autoPassWhenIdle: false });
    render(<CastingOverlay />);

    expect(screen.getByRole('group', { name: 'Optional costs' })).toBeInTheDocument();
    expect(mockActivateManaAbility).not.toHaveBeenCalled();
  });
});
