import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { ActionsList } from '../ActionsList';
import { CastingOverlay } from '../CastingOverlay';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import { LegalActionType } from '@/types/enums';
import type { LegalAction } from '@/types/models';
import { ATTACK_ACTIONS, BOLT, GAME_ID, IN_GAME, MAIN_PHASE_ACTIONS, ME, MOUNTAIN_IN_HAND } from './gameA11yFixtures';

const playLand = vi.fn();

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({
    playLand,
    castSpell: vi.fn(),
    activateAbility: vi.fn(),
    activateManaAbility: vi.fn(),
    isLoading: false,
    error: null,
  }),
}));
vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => undefined }));
vi.mock('../useCardOracle', () => ({ useCardOracle: () => ({ data: undefined, loading: false }) }));

function renderActions(legalActions: LegalAction[] = MAIN_PHASE_ACTIONS, withCastOverlay = false) {
  useGameStore.setState({ gameState: IN_GAME, legalActions });
  return render(<>{withCastOverlay && <CastingOverlay />}<ActionsList /></>);
}

describe('ActionsList', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useUiStore.setState({ autoPassWhenIdle: false });
    useLobbyStore.setState({ gameId: GAME_ID, playerId: ME });
  });

  it('lists every legal play as a button under Lands, Spells and Abilities', () => {
    renderActions();

    const lands = screen.getByRole('group', { name: 'Lands' });
    const spells = screen.getByRole('group', { name: 'Spells' });
    const abilities = screen.getByRole('group', { name: 'Abilities' });
    expect(within(lands).getByRole('button', { name: /Play Mountain/ })).toBeInTheDocument();
    expect(within(spells).getByRole('button', { name: /Cast Lightning Bolt/ })).toBeInTheDocument();
    expect(within(spells).getByRole('img', { name: 'Mana cost: {R}' })).toBeInTheDocument();
    expect(within(abilities).getByRole('button', { name: /Use Flooded Strand: .*Search library/ })).toBeInTheDocument();
    expect(lands.parentElement).toHaveAttribute('aria-label', 'Actions');
  });

  it('plays a land from its button', async () => {
    renderActions();
    await userEvent.click(screen.getByRole('button', { name: /Play Mountain/ }));
    expect(playLand).toHaveBeenCalledWith(MOUNTAIN_IN_HAND);
  });

  it('opens the cast flow from its button with the card name and cost', async () => {
    renderActions();
    await userEvent.click(screen.getByRole('button', { name: /Cast Lightning Bolt/ }));
    expect(useUiStore.getState().pendingCast).toMatchObject({
      objectId: BOLT,
      cardName: 'Lightning Bolt',
      manaCost: ['{R}'],
      targetRequirements: [{ validKinds: ['CREATURE', 'PLAYER'] }],
    });
  });

  it('presses a play with its number key', () => {
    renderActions();
    fireEvent.keyDown(window, { key: '2' });
    expect(useUiStore.getState().pendingCast?.objectId).toBe(BOLT);
  });

  it('lists combat declaration under Combat', () => {
    renderActions(ATTACK_ACTIONS);
    const combat = screen.getByRole('group', { name: 'Combat' });
    expect(within(combat).getByRole('region', { name: 'Declare attackers' })).toBeInTheDocument();
    expect(within(combat).getByRole('button', { name: /Grizzly Bears/ })).toBeInTheDocument();
  });

  it('says when there is nothing to play', () => {
    renderActions([{ actionType: LegalActionType.PASS_PRIORITY }]);
    expect(screen.getByText('No lands, spells or abilities to play right now.')).toBeInTheDocument();
  });

  it('chooses a player target with the keyboard from the casting overlay', async () => {
    renderActions(MAIN_PHASE_ACTIONS, true);
    await userEvent.click(screen.getByRole('button', { name: /Cast Lightning Bolt/ }));
    useUiStore.getState().startCasting({
      objectId: BOLT,
      cardName: 'Lightning Bolt',
      manaValue: 1,
      manaCost: [],
      targetRequirements: [{ validKinds: ['PLAYER'] }],
    });
    await userEvent.click(await screen.findByRole('button', { name: 'Choose Targets' }));

    const target = screen.getByRole('button', { name: 'Target Bob (opponent)' });
    target.focus();
    expect(target).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    expect(screen.getByRole('button', { name: 'Remove target Bob (opponent)' })).toBeInTheDocument();
  });
});
