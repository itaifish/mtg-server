import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { ActionsList } from '../ActionsList';
import { CastingOverlay } from '../CastingOverlay';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import { objectTarget, playerTarget } from '@/types/actions';
import { LegalActionType, TargetKind } from '@/types/enums';
import type { LegalAction, TargetRequirement } from '@/types/models';
import { GAME_ID, GOBLIN, IN_GAME, ME, OPPONENT } from './gameA11yFixtures';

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

const RAL = 71;
const MINUS_TWO_INDEX = 1;
const MINUS_TWO = 'Ral deals 3 damage divided as you choose among one or two targets';
const ONE_TARGET = 1;
const NO_TARGET = 0;

const ANY_TARGET: TargetRequirement = {
  validKinds: [TargetKind.PLAYER, TargetKind.CREATURE],
  legalTargets: [playerTarget(OPPONENT), objectTarget(GOBLIN)],
};

/** Ral's -2 with two target slots. The server says how many of them must be chosen. */
function minusTwo(fewestTargets?: number): LegalAction {
  return {
    actionType: LegalActionType.ACTIVATE_ABILITY,
    objectId: RAL,
    abilityIndex: MINUS_TWO_INDEX,
    description: MINUS_TWO,
    targetRequirements: [ANY_TARGET, ANY_TARGET],
    fewestTargets,
  };
}

async function startMinusTwo(ability: LegalAction) {
  useGameStore.setState({
    gameState: { ...IN_GAME, stack: [] },
    legalActions: [{ actionType: LegalActionType.PASS_PRIORITY }, ability],
  });
  render(<><CastingOverlay /><ActionsList /></>);
  await userEvent.click(screen.getByRole('button', { name: /: Ral deals 3 damage/ }));
  await userEvent.click(screen.getByRole('button', { name: 'Choose Targets' }));
  return screen.getByRole('group', { name: /^Activating / });
}

describe('CastingOverlay with optional target slots', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    activateAbility.mockResolvedValue(undefined);
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useUiStore.setState({ autoTapLands: false, autoPassWhenIdle: false });
    useLobbyStore.setState({ gameId: GAME_ID, playerId: ME });
  });

  it('activates with one target when the server needs at least one of two', async () => {
    const frame = await startMinusTwo(minusTwo(ONE_TARGET));

    expect(within(frame).getByText(/Pick up to 2 targets .* \(0\/2\)\. Choose at least 1\./)).toBeInTheDocument();
    const activate = within(frame).getByRole('button', { name: 'Activate' });
    expect(activate).toBeDisabled();

    await userEvent.click(within(frame).getByRole('button', { name: 'Target Bob (opponent)' }));
    expect(activate).toBeEnabled();
    await userEvent.click(activate);

    expect(activateAbility).toHaveBeenCalledWith(RAL, MINUS_TWO_INDEX, [], [playerTarget(OPPONENT)]);
  });

  it('still offers the second target after the first', async () => {
    const frame = await startMinusTwo(minusTwo(ONE_TARGET));

    await userEvent.click(within(frame).getByRole('button', { name: 'Target Bob (opponent)' }));
    await userEvent.click(within(frame).getByRole('button', { name: 'Target Goblin Guide' }));
    await userEvent.click(within(frame).getByRole('button', { name: 'Activate' }));

    expect(activateAbility).toHaveBeenCalledWith(
      RAL, MINUS_TWO_INDEX, [], [playerTarget(OPPONENT), objectTarget(GOBLIN)],
    );
  });

  it('requires every target when the server sends no fewest count', async () => {
    const frame = await startMinusTwo(minusTwo());

    expect(within(frame).getByText(/^Pick a target below or click it on the table \(0\/2\)\./)).toBeInTheDocument();
    await userEvent.click(within(frame).getByRole('button', { name: 'Target Bob (opponent)' }));

    expect(within(frame).getByRole('button', { name: 'Activate' })).toBeDisabled();
  });

  it('can confirm with no target when none is required', async () => {
    const frame = await startMinusTwo(minusTwo(NO_TARGET));

    expect(within(frame).getByText(/You can also choose none\./)).toBeInTheDocument();
    await userEvent.click(within(frame).getByRole('button', { name: 'Activate' }));

    expect(activateAbility).toHaveBeenCalledWith(RAL, MINUS_TWO_INDEX, [], []);
  });
});
