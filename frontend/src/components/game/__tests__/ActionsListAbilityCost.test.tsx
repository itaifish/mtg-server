import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { ActionsList } from '../ActionsList';
import { CastingOverlay } from '../CastingOverlay';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import { LegalActionType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction } from '@/types/models';
import { GAME_ID, IN_GAME, ME } from './gameA11yFixtures';

const activateAbility = vi.fn();

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({
    playLand: vi.fn(),
    castSpell: vi.fn(),
    activateAbility,
    activateManaAbility: vi.fn(),
    isLoading: false,
    error: null,
  }),
}));
vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => undefined }));
vi.mock('../useCardOracle', () => ({ useCardOracle: () => ({ data: undefined, loading: false }) }));

const STREET_WRAITH = 61;
const CYCLING_INDEX = 0;
const CYCLING = 'Pay 2 life, Discard this card: Draw a card';

/** Street Wraith in hand. Its cycling costs 2 life, and {3}{B}{B} on the card is for casting it. */
const WRAITH_IN_HAND: GetGameStateResponse = {
  ...IN_GAME,
  stack: [],
  hand: [
    {
      objectId: STREET_WRAITH,
      name: 'Street Wraith',
      oracleId: 'oracle-street-wraith',
      cardTypes: ['Creature'],
      manaCost: ['{3}', '{B}', '{B}'],
      manaValue: 5,
    },
  ],
};

const CYCLING_ACTIONS: LegalAction[] = [
  { actionType: LegalActionType.PASS_PRIORITY },
  { actionType: LegalActionType.ACTIVATE_ABILITY, objectId: STREET_WRAITH, abilityIndex: CYCLING_INDEX, description: CYCLING },
];

describe('ActionsList ability with no mana cost', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useUiStore.setState({ autoPassWhenIdle: false });
    useLobbyStore.setState({ gameId: GAME_ID, playerId: ME });
    useGameStore.setState({ gameState: WRAITH_IN_HAND, legalActions: CYCLING_ACTIONS });
  });

  it('activates cycling without asking for the mana cost of the card', async () => {
    render(<><CastingOverlay /><ActionsList /></>);

    await userEvent.click(screen.getByRole('button', { name: /^Cycle Street Wraith/ }));
    expect(useUiStore.getState().pendingCast?.manaCost).toEqual([]);

    const frame = screen.getByRole('group', { name: /^Activating Street Wraith/ });
    expect(within(frame).getByText(/No mana is needed/)).toBeInTheDocument();
    await userEvent.click(within(frame).getByRole('button', { name: 'Activate' }));
    expect(activateAbility).toHaveBeenCalledWith(STREET_WRAITH, CYCLING_INDEX, [], undefined);
  });
});
