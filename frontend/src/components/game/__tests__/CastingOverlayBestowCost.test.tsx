import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { ActionsList } from '../ActionsList';
import { BESTOW_PAY_HINT, CastingOverlay } from '../CastingOverlay';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import { objectTarget } from '@/types/actions';
import { CastWay, LegalActionType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction, ManaPoolInfo } from '@/types/models';
import type { CardOracle } from '../useCardOracle';
import { GAME_ID, ME } from './gameA11yFixtures';
import { CAST_PHOENIX, MY_BEARS, TARGET_GAME } from './legalTargetFixtures';

const mockCastSpell = vi.fn();
const mockActivateManaAbility = vi.fn();
const mockOracle = vi.fn<(name?: string) => { data: CardOracle | null; loading: boolean }>();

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
vi.mock('../useCardOracle', () => ({ useCardOracle: (name?: string) => mockOracle(name) }));

const PHOENIX_NAME = "Detective's Phoenix";
const PHOENIX_ORACLE: CardOracle = {
  name: PHOENIX_NAME,
  typeLine: 'Enchantment Creature \u2014 Phoenix Detective',
  oracleText: 'Bestow\u2014{R}, Collect evidence 6. (To pay this bestow cost, pay {R} and exile cards with total mana value 6 or greater from your graveyard.)\nFlying, haste',
};
const MOUNTAIN = 40;
const NO_MANA = { unrestricted: 0 };
const BESTOW = 'Bestow onto a creature';
/** castSpell(objectId, payment, targets, x, castWay) */
const CAST_WAY_ARG = 4;

function redPool(amount: number): ManaPoolInfo {
  return { white: NO_MANA, blue: NO_MANA, black: NO_MANA, red: { unrestricted: amount }, green: NO_MANA, colorless: NO_MANA };
}

const EMPTY_POOL_GAME: GetGameStateResponse = {
  ...TARGET_GAME,
  players: TARGET_GAME.players.map((player) => (player.playerId === ME ? { ...player, manaPool: redPool(0) } : player)),
};

const TAP_MOUNTAIN: LegalAction = {
  actionType: LegalActionType.ACTIVATE_MANA_ABILITY,
  objectId: MOUNTAIN,
  abilityIndex: 0,
  manaProduced: redPool(1),
};

async function bestowPhoenix(game: GetGameStateResponse) {
  useGameStore.setState({
    gameState: game,
    legalActions: [{ actionType: LegalActionType.PASS_PRIORITY }, CAST_PHOENIX, TAP_MOUNTAIN],
  });
  render(<><CastingOverlay /><ActionsList /></>);
  await userEvent.click(screen.getByRole('button', { name: /Cast Detective's Phoenix/ }));
  await userEvent.click(screen.getByRole('button', { name: BESTOW }));
}

describe('CastingOverlay paying a bestow cost', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mockCastSpell.mockResolvedValue(undefined);
    mockActivateManaAbility.mockResolvedValue(undefined);
    mockOracle.mockImplementation((name) => ({ data: name === PHOENIX_NAME ? PHOENIX_ORACLE : null, loading: false }));
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useUiStore.setState({ autoTapLands: true, autoPassWhenIdle: false });
    useLobbyStore.setState({ gameId: GAME_ID, playerId: ME });
  });

  it('taps a land for the bestow cost when the pool is empty', async () => {
    await bestowPhoenix(EMPTY_POOL_GAME);

    await waitFor(() => expect(mockActivateManaAbility).toHaveBeenCalledWith(MOUNTAIN, 0));
    expect(mockCastSpell).not.toHaveBeenCalled();
  });

  it('goes to the targets once the pool covers the bestow cost, and sends an empty payment', async () => {
    await bestowPhoenix(TARGET_GAME);

    await userEvent.click(screen.getByRole('button', { name: 'Target Grizzly Bears' }));
    await userEvent.click(screen.getByRole('button', { name: 'Cast' }));

    await waitFor(() => expect(mockCastSpell).toHaveBeenCalledTimes(1));
    expect(mockActivateManaAbility).not.toHaveBeenCalled();
    expect(mockCastSpell.mock.calls[0][1]).toEqual([]);
    expect(mockCastSpell.mock.calls[0][2]).toEqual([objectTarget(MY_BEARS)]);
    expect(mockCastSpell.mock.calls[0][CAST_WAY_ARG]).toBe(CastWay.BESTOW);
  });

  it('shows the bestow cost and offers to pay it when auto-tap is off', async () => {
    useUiStore.setState({ autoTapLands: false });
    await bestowPhoenix(EMPTY_POOL_GAME);

    expect(screen.getByRole('button', { name: 'Choose Targets' })).toBeDisabled();
    expect(screen.queryByText(BESTOW_PAY_HINT, { exact: false })).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Pay automatically' }));

    await waitFor(() => expect(mockActivateManaAbility).toHaveBeenCalledWith(MOUNTAIN, 0));
  });

  it('leaves the tapping to the player while the card text is not loaded', async () => {
    mockOracle.mockReturnValue({ data: null, loading: true });
    await bestowPhoenix(EMPTY_POOL_GAME);

    expect(screen.getByText(BESTOW_PAY_HINT, { exact: false })).toBeInTheDocument();
    expect(mockActivateManaAbility).not.toHaveBeenCalled();
  });
});
