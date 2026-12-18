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
import { GAME_ID, ME, OPPONENT } from './gameA11yFixtures';
import {
  BLAZE,
  BOB_GOBLIN,
  CAROL_CHANDRA,
  CAROL_SWIFTSPEAR,
  CAST_BLAZE,
  CHANDRA_NAME,
  THIRD_PLAYER_NAME,
  THREE_PLAYER_GAME,
} from './targetRelationFixtures';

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

const FIRST_TARGETS = [
  'Target Alice (you)',
  'Target Bob (opponent)',
  `Target ${THIRD_PLAYER_NAME} (opponent)`,
  `Target ${CHANDRA_NAME} (${THIRD_PLAYER_NAME}'s)`,
];
const BOB_CREATURE = "Target Goblin Guide (Bob's)";
const CAROL_CREATURE = `Target Monastery Swiftspear (${THIRD_PLAYER_NAME}'s)`;
const BOB_HINT = 'Target 2 must be controlled by Bob, the player you chose for target 1.';
const CAROL_HINT = `Target 2 must be controlled by ${THIRD_PLAYER_NAME}, the player you chose for target 1.`;
const CHANDRA_HINT = `Target 2 must be controlled by ${THIRD_PLAYER_NAME}, who controls ${CHANDRA_NAME}, your target 1.`;

async function startBlaze() {
  useGameStore.setState({
    gameState: THREE_PLAYER_GAME,
    legalActions: [{ actionType: LegalActionType.PASS_PRIORITY }, CAST_BLAZE],
  });
  render(<><CastingOverlay /><ActionsList /></>);
  await userEvent.click(screen.getByRole('button', { name: /Cast Searing Blaze/ }));
}

function offeredTargets(): string[] {
  const group = screen.getByRole('group', { name: 'Legal targets' });
  return within(group).getAllByRole('button').map((button) => button.getAttribute('aria-label') ?? '');
}

const choose = (label: string) => userEvent.click(screen.getByRole('button', { name: new RegExp(`^Target ${label} \\(`) }));
const chosenTargets = () => useUiStore.getState().targetingMode?.selectedTargets;

describe('CastingOverlay with a target that depends on an earlier one, in a game of three players', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mockCastSpell.mockResolvedValue(undefined);
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useUiStore.setState({ autoTapLands: true, autoPassWhenIdle: false });
    useLobbyStore.setState({ gameId: GAME_ID, playerId: ME });
  });

  it('offers every player and planeswalker for the first target, with no word about a relation', async () => {
    await startBlaze();

    expect(offeredTargets()).toEqual(FIRST_TARGETS);
    expect(screen.queryByText(/must be controlled by/)).not.toBeInTheDocument();
  });

  it('offers only the creature of the second player once that player is chosen, and says why', async () => {
    await startBlaze();

    await choose('Bob');

    expect(offeredTargets()).toEqual([BOB_CREATURE]);
    expect(screen.getByText(BOB_HINT)).toBeInTheDocument();
  });

  it('offers only the creature of the third player once that player is chosen, and says why', async () => {
    await startBlaze();

    await choose(THIRD_PLAYER_NAME);

    expect(offeredTargets()).toEqual([CAROL_CREATURE]);
    expect(screen.getByText(CAROL_HINT)).toBeInTheDocument();
  });

  it('offers the creature of the controller of a chosen planeswalker', async () => {
    await startBlaze();

    await choose(CHANDRA_NAME);

    expect(offeredTargets()).toEqual([CAROL_CREATURE]);
    expect(screen.getByText(CHANDRA_HINT)).toBeInTheDocument();
  });

  it('ignores a click on the table on a creature of another player', async () => {
    await startBlaze();
    await choose('Bob');

    useUiStore.getState().addTarget(objectTarget(CAROL_SWIFTSPEAR));

    expect(chosenTargets()).toEqual([playerTarget(OPPONENT)]);
    expect(screen.getByRole('button', { name: 'Cast' })).toBeDisabled();
  });

  it('takes the creature out with the player, and offers the creature of the next player chosen', async () => {
    await startBlaze();
    await choose('Bob');
    await choose('Goblin Guide');
    expect(chosenTargets()).toEqual([playerTarget(OPPONENT), objectTarget(BOB_GOBLIN)]);

    await userEvent.click(screen.getByRole('button', { name: 'Remove target Bob (opponent)' }));
    expect(chosenTargets()).toEqual([]);
    expect(offeredTargets()).toEqual(FIRST_TARGETS);

    await choose(THIRD_PLAYER_NAME);
    expect(offeredTargets()).toEqual([CAROL_CREATURE]);
  });

  it('casts with the related pair', async () => {
    await startBlaze();
    await choose(CHANDRA_NAME);
    await choose('Monastery Swiftspear');

    await userEvent.click(screen.getByRole('button', { name: 'Cast' }));

    await waitFor(() => expect(mockCastSpell).toHaveBeenCalledTimes(1));
    expect(mockCastSpell.mock.calls[0][0]).toBe(BLAZE);
    expect(mockCastSpell.mock.calls[0][2]).toEqual([objectTarget(CAROL_CHANDRA), objectTarget(CAROL_SWIFTSPEAR)]);
  });
});
