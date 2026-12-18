import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { ActionsList } from '../ActionsList';
import { BESTOW_PAY_HINT, CastingOverlay } from '../CastingOverlay';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import { objectTarget } from '@/types/actions';
import { CastWay, LegalActionType, TargetKind } from '@/types/enums';
import type { LegalAction } from '@/types/models';
import { GAME_ID, ME } from './gameA11yFixtures';
import { CAST_BOLT, CAST_PHOENIX, MY_BEARS, PHOENIX, TARGET_GAME, THEIR_GOBLIN } from './legalTargetFixtures';

const mockCastSpell = vi.fn();

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({
    playLand: vi.fn(),
    castSpell: mockCastSpell,
    activateAbility: vi.fn(),
    activateManaAbility: vi.fn(),
    isLoading: false,
    error: null,
  }),
}));
vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => undefined }));
vi.mock('../useCardOracle', () => ({ useCardOracle: () => ({ data: undefined, loading: false }) }));

const AS_CREATURE = 'Cast as a creature';
const BESTOW = 'Bestow onto a creature';
/** castSpell(objectId, payment, targets, x, castWay) */
const CAST_WAY_ARG = 4;

async function start(cast: LegalAction, name: RegExp) {
  useGameStore.setState({
    gameState: TARGET_GAME,
    legalActions: [{ actionType: LegalActionType.PASS_PRIORITY }, cast],
  });
  render(<><CastingOverlay /><ActionsList /></>);
  await userEvent.click(screen.getByRole('button', { name }));
}

const startPhoenix = (cast: LegalAction = CAST_PHOENIX) => start(cast, /Cast Detective's Phoenix/);

describe('CastingOverlay for a spell with a bestow target', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mockCastSpell.mockResolvedValue(undefined);
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useUiStore.setState({ autoTapLands: true, autoPassWhenIdle: false });
    useLobbyStore.setState({ gameId: GAME_ID, playerId: ME });
  });

  it('asks whether to bestow before it pays or casts', async () => {
    await startPhoenix();

    expect(screen.getByRole('button', { name: AS_CREATURE })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: BESTOW })).toBeEnabled();
    expect(mockCastSpell).not.toHaveBeenCalled();
    expect(useUiStore.getState().targetingMode).toBeNull();
  });

  it('casts with no target as a creature', async () => {
    await startPhoenix();

    await userEvent.click(screen.getByRole('button', { name: AS_CREATURE }));

    await waitFor(() => expect(mockCastSpell).toHaveBeenCalledTimes(1));
    expect(mockCastSpell.mock.calls[0][0]).toBe(PHOENIX);
    expect(mockCastSpell.mock.calls[0][2]).toBeUndefined();
    expect(mockCastSpell.mock.calls[0][CAST_WAY_ARG]).toBe(CastWay.NORMAL);
  });

  it('offers the creatures the server lists for bestow and casts with the one chosen', async () => {
    await startPhoenix();

    await userEvent.click(screen.getByRole('button', { name: BESTOW }));
    expect(screen.getByText(BESTOW_PAY_HINT, { exact: false })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Choose Targets' }));

    const offered = within(screen.getByRole('group', { name: 'Legal targets' })).getAllByRole('button');
    expect(offered.map((button) => button.getAttribute('aria-label'))).toEqual([
      'Target Grizzly Bears (yours)',
      "Target Goblin Guide (Bob's)",
    ]);
    expect(useUiStore.getState().targetingMode?.legalTargets).toEqual([
      [objectTarget(MY_BEARS), objectTarget(THEIR_GOBLIN)],
    ]);

    await userEvent.click(screen.getByRole('button', { name: 'Target Grizzly Bears (yours)' }));
    await userEvent.click(screen.getByRole('button', { name: 'Cast' }));

    await waitFor(() => expect(mockCastSpell).toHaveBeenCalledTimes(1));
    expect(mockCastSpell.mock.calls[0][2]).toEqual([objectTarget(MY_BEARS)]);
    // The server pays the bestow cost from the pool, so the creature's cost is not sent.
    expect(mockCastSpell.mock.calls[0][1]).toEqual([]);
    // The way goes with the cast, so the server does not ask a second time.
    expect(mockCastSpell.mock.calls[0][CAST_WAY_ARG]).toBe(CastWay.BESTOW);
  });

  it('does not offer bestow when the server lists no creature for it', async () => {
    await startPhoenix({ ...CAST_PHOENIX, bestowTarget: { validKinds: [TargetKind.CREATURE], legalTargets: [] } });

    expect(screen.getByRole('button', { name: BESTOW })).toBeDisabled();
    expect(screen.getByRole('button', { name: AS_CREATURE })).toBeEnabled();
  });

  it('asks again for the next cast of the card', async () => {
    await startPhoenix();
    await userEvent.click(screen.getByRole('button', { name: BESTOW }));
    await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));

    await userEvent.click(screen.getByRole('button', { name: /Cast Detective's Phoenix/ }));

    expect(screen.getByRole('button', { name: AS_CREATURE })).toBeInTheDocument();
    expect(useUiStore.getState().targetingMode).toBeNull();
  });

  it('does not ask for a spell without a bestow target', async () => {
    await start(CAST_BOLT, /Cast Lightning Bolt/);

    expect(screen.queryByRole('button', { name: BESTOW })).not.toBeInTheDocument();
    expect(screen.getByText('Choose targets for Lightning Bolt')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: "Target Goblin Guide (Bob's)" }));
    await userEvent.click(screen.getByRole('button', { name: 'Cast' }));
    await waitFor(() => expect(mockCastSpell).toHaveBeenCalledTimes(1));
    expect(mockCastSpell.mock.calls[0][CAST_WAY_ARG]).toBeUndefined();
  });
});
