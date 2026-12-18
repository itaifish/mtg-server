import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { ActionsList } from '../ActionsList';
import { CastingOverlay } from '../CastingOverlay';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import { objectTarget, playerTarget } from '@/types/actions';
import { LegalActionType } from '@/types/enums';
import type { LegalAction } from '@/types/models';
import { GAME_ID, ME, OPPONENT } from './gameA11yFixtures';
import {
  BOLT,
  CAST_BOLT,
  CAST_BOLT_KINDS_ONLY,
  MY_BEARS,
  TARGET_GAME,
  THEIR_GOBLIN,
  THEIR_HEXPROOF,
} from './legalTargetFixtures';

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

const LISTED = ['Target Alice (you)', 'Target Bob (opponent)', 'Target Grizzly Bears (yours)', "Target Goblin Guide (Bob's)"];
const HEXPROOF_BUTTON = "Target Slippery Bogle (Bob's)";

async function startBolt(cast: LegalAction) {
  useGameStore.setState({
    gameState: TARGET_GAME,
    legalActions: [{ actionType: LegalActionType.PASS_PRIORITY }, cast],
  });
  render(<><CastingOverlay /><ActionsList /></>);
  await userEvent.click(screen.getByRole('button', { name: /Cast Lightning Bolt/ }));
}

function offeredTargets(): string[] {
  const group = screen.getByRole('group', { name: 'Legal targets' });
  return within(group).getAllByRole('button').map((button) => button.getAttribute('aria-label') ?? '');
}

const chosenTargets = () => useUiStore.getState().targetingMode?.selectedTargets;

describe('CastingOverlay with the server\'s legal targets', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mockCastSpell.mockResolvedValue(undefined);
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useUiStore.setState({ autoTapLands: true, autoPassWhenIdle: false });
    useLobbyStore.setState({ gameId: GAME_ID, playerId: ME });
  });

  it('offers the targets the server lists, in its order, and not a hexproof creature of the same kind', async () => {
    await startBolt(CAST_BOLT);

    expect(offeredTargets()).toEqual(LISTED);
    expect(screen.queryByRole('button', { name: HEXPROOF_BUTTON })).not.toBeInTheDocument();
  });

  it('gives the table the list for each target', async () => {
    await startBolt(CAST_BOLT);

    expect(useUiStore.getState().targetingMode?.legalTargets).toEqual([
      [playerTarget(ME), playerTarget(OPPONENT), objectTarget(MY_BEARS), objectTarget(THEIR_GOBLIN)],
    ]);
  });

  it('ignores a click on the table on a creature the server does not list', async () => {
    await startBolt(CAST_BOLT);

    useUiStore.getState().addTarget(objectTarget(THEIR_HEXPROOF));

    expect(chosenTargets()).toEqual([]);
    expect(screen.getByRole('button', { name: 'Cast' })).toBeDisabled();
  });

  it('casts with the listed target the player chose', async () => {
    await startBolt(CAST_BOLT);

    await userEvent.click(screen.getByRole('button', { name: "Target Goblin Guide (Bob's)" }));
    await userEvent.click(screen.getByRole('button', { name: 'Cast' }));

    await waitFor(() => expect(mockCastSpell).toHaveBeenCalledTimes(1));
    expect(mockCastSpell.mock.calls[0][0]).toBe(BOLT);
    expect(mockCastSpell.mock.calls[0][2]).toEqual([objectTarget(THEIR_GOBLIN)]);
  });

  it('falls back to the kinds of the target for a server that sends no list', async () => {
    await startBolt(CAST_BOLT_KINDS_ONLY);

    expect(offeredTargets()).toEqual([...LISTED, HEXPROOF_BUTTON]);
    expect(useUiStore.getState().targetingMode?.legalTargets).toBeUndefined();
  });

  it('leaves the choice to that server when the table is clicked', async () => {
    await startBolt(CAST_BOLT_KINDS_ONLY);

    useUiStore.getState().addTarget(objectTarget(THEIR_HEXPROOF));

    expect(chosenTargets()).toEqual([objectTarget(THEIR_HEXPROOF)]);
  });
});
