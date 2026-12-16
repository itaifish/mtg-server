import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { ActionsList } from '../ActionsList';
import { CastingOverlay } from '../CastingOverlay';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import { LegalActionType, ManaType } from '@/types/enums';
import { GAME_ID, ME } from './gameA11yFixtures';
import {
  bluePool,
  COST_NOTE,
  DISPUTE,
  disputeActions,
  disputeGame,
  FIRST_ISLAND,
  PREORDAIN,
  SILENCE,
} from './targetCostFixtures';

const mockActivateManaAbility = vi.fn();
const mockCastSpell = vi.fn();

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({
    playLand: vi.fn(),
    castSpell: mockCastSpell,
    activateAbility: vi.fn(),
    activateManaAbility: mockActivateManaAbility,
    isLoading: false,
    error: null,
  }),
}));
vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => undefined }));
vi.mock('../useCardOracle', () => ({ useCardOracle: () => ({ data: undefined, loading: false }) }));

const THREE_ISLANDS = 3;
const FULL_COST_LABEL = 'Mana cost: {2} {U}';
const BLUE_SPELL_COST_LABEL = 'Mana cost: {0} {U}';
const AUTO_TAP_BLOCKED = /Auto-tap cannot cover this cost/;

/** The server's answer to a tapped Island: one more blue mana, and the Island's ability is gone. */
function tapForBlue(objectId: number) {
  const { gameState, legalActions } = useGameStore.getState();
  if (!gameState) return;
  const blue = gameState.players.find((player) => player.playerId === ME)?.manaPool?.blue.unrestricted ?? 0;
  useGameStore.setState({
    gameState: {
      ...gameState,
      actionCount: gameState.actionCount + 1,
      players: gameState.players.map((player) => (
        player.playerId === ME ? { ...player, manaPool: bluePool(blue + 1) } : player
      )),
    },
    legalActions: legalActions.filter((action) => (
      action.actionType !== LegalActionType.ACTIVATE_MANA_ABILITY || action.objectId !== objectId
    )),
  });
}

function renderGame(islands: number, blueInPool = 0) {
  useGameStore.setState({ gameState: disputeGame(blueInPool), legalActions: disputeActions(islands) });
  return render(<><CastingOverlay /><ActionsList /></>);
}

async function startCast() {
  await userEvent.click(screen.getByRole('button', { name: /Cast Mystical Dispute/ }));
}

async function chooseTarget(name: string) {
  await userEvent.click(screen.getByRole('button', { name: `Target ${name}` }));
  await userEvent.click(screen.getByRole('button', { name: 'Confirm Targets' }));
}

function shownCost(): HTMLElement {
  return within(screen.getByRole('status')).getByRole('img', { name: /^Mana cost:/ });
}

describe('CastingOverlay with a cost that depends on the targets', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mockActivateManaAbility.mockImplementation(async (objectId: number) => tapForBlue(objectId));
    mockCastSpell.mockResolvedValue(undefined);
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useUiStore.setState({ autoTapLands: true, autoPassWhenIdle: false });
    useLobbyStore.setState({ gameId: GAME_ID, playerId: ME });
  });

  it('asks for the targets before it taps a land', async () => {
    renderGame(THREE_ISLANDS);

    await startCast();

    expect(screen.getByText('Choose targets for Mystical Dispute')).toBeInTheDocument();
    expect(screen.getByText(COST_NOTE)).toBeInTheDocument();
    expect(mockActivateManaAbility).not.toHaveBeenCalled();
  });

  it('shows the cost of the targets chosen so far', async () => {
    renderGame(THREE_ISLANDS);
    await startCast();

    expect(shownCost()).toHaveAccessibleName(FULL_COST_LABEL);
    await userEvent.click(screen.getByRole('button', { name: 'Target Preordain' }));

    expect(shownCost()).toHaveAccessibleName(BLUE_SPELL_COST_LABEL);
  });

  it('pays {U} for Mystical Dispute against a blue spell', async () => {
    renderGame(THREE_ISLANDS);
    await startCast();

    await chooseTarget('Preordain');

    await waitFor(() => expect(mockCastSpell).toHaveBeenCalledWith(
      DISPUTE,
      [{ paidWith: [] }, { paidWith: [ManaType.BLUE] }],
      [{ object: { objectId: PREORDAIN } }],
      undefined,
    ));
    expect(mockActivateManaAbility).toHaveBeenCalledTimes(1);
    expect(mockActivateManaAbility).toHaveBeenCalledWith(FIRST_ISLAND, 0);
  });

  it('pays the full cost for Mystical Dispute against a spell of another color', async () => {
    renderGame(THREE_ISLANDS);
    await startCast();

    await chooseTarget('Silence');

    await waitFor(() => expect(mockCastSpell).toHaveBeenCalledWith(
      DISPUTE,
      [{ paidWith: [ManaType.BLUE, ManaType.BLUE] }, { paidWith: [ManaType.BLUE] }],
      [{ object: { objectId: SILENCE } }],
      undefined,
    ));
    expect(mockActivateManaAbility).toHaveBeenCalledTimes(THREE_ISLANDS);
  });

  it('casts from the pool after the targets when lands are tapped by hand', async () => {
    useUiStore.setState({ autoTapLands: false });
    renderGame(0, 1);
    await startCast();

    await chooseTarget('Preordain');
    expect(screen.getByRole('img', { name: BLUE_SPELL_COST_LABEL })).toBeInTheDocument();
    expect(mockCastSpell).not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole('button', { name: 'Cast' }));

    await waitFor(() => expect(mockCastSpell).toHaveBeenCalledWith(
      DISPUTE,
      [{ paidWith: [] }, { paidWith: [ManaType.BLUE] }],
      [{ object: { objectId: PREORDAIN } }],
      undefined,
    ));
  });

  it('does not pay the full cost from one land when the target gives no lower cost', async () => {
    renderGame(1);
    await startCast();

    await chooseTarget('Silence');

    expect(await screen.findByText(AUTO_TAP_BLOCKED)).toBeInTheDocument();
    expect(mockCastSpell).not.toHaveBeenCalled();
    expect(mockActivateManaAbility).not.toHaveBeenCalled();
  });
});
