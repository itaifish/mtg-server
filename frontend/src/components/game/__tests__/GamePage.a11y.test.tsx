import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { GamePage } from '../GamePage';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useToastStore } from '@/stores/toastStore';
import { useUiStore } from '@/stores/uiStore';
import { LegalActionType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction } from '@/types/models';
import { axe } from '@/test/axe';
import {
  ATTACK_ACTIONS, BEING_ATTACKED, BLOCK_ACTIONS, BOLT, GAME_ID, IN_GAME, MAIN_PHASE_ACTIONS, ME, MULLIGAN,
} from './gameA11yFixtures';

vi.mock('@/api/hooks', () => {
  const client = {};
  return { useApiClient: () => client };
});

vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => undefined }));
vi.mock('../useCardOracle', () => ({ useCardOracle: () => ({ data: undefined, loading: false }) }));

function renderGame(gameState: GetGameStateResponse, legalActions: LegalAction[]) {
  useGameStore.setState({ gameState, legalActions, legalActionsActionCount: gameState.actionCount });
  return render(
    <MemoryRouter initialEntries={[`/game/${GAME_ID}`]}>
      <Routes>
        <Route path="/game/:gameId" element={<GamePage />} />
      </Routes>
    </MemoryRouter>,
  );
}

describe('GamePage accessibility', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useUiStore.setState({ autoPassWhenIdle: false });
    useToastStore.getState().clear();
    useLobbyStore.setState({ gameId: GAME_ID, playerId: ME });
    useGameStore.setState({ startPolling: vi.fn(), stopPolling: vi.fn(), submitAction: vi.fn().mockResolvedValue(undefined) });
  });

  it('has no serious or critical violations in a main phase with plays, a stack and toasts', async () => {
    useToastStore.getState().showError('That land is tapped.');
    useToastStore.getState().showNotice('The game changed, please check again.');
    const { baseElement } = renderGame(IN_GAME, MAIN_PHASE_ACTIONS);
    expect(screen.getByRole('region', { name: 'Actions' })).toBeInTheDocument();
    expect(await axe(baseElement)).toHaveNoViolations();
  });

  it('has no serious or critical violations while choosing targets', async () => {
    const { baseElement } = renderGame(IN_GAME, MAIN_PHASE_ACTIONS);
    useUiStore.getState().startCasting({ objectId: BOLT, cardName: 'Lightning Bolt', manaValue: 1, manaCost: [], targetRequirements: MAIN_PHASE_ACTIONS[3].targetRequirements });
    await userEvent.click(await screen.findByRole('button', { name: 'Choose Targets' }));
    await userEvent.click(screen.getByRole('button', { name: 'Target Bob (opponent)' }));
    expect(screen.getByRole('button', { name: 'Remove target Bob (opponent)' })).toBeInTheDocument();
    expect(await axe(baseElement)).toHaveNoViolations();
  });

  it('has no serious or critical violations while declaring attackers', async () => {
    const { baseElement } = renderGame({ ...IN_GAME, stack: [] }, ATTACK_ACTIONS);
    await userEvent.click(screen.getByRole('button', { name: /Grizzly Bears/ }));
    expect(await axe(baseElement)).toHaveNoViolations();
  });

  it('has no serious or critical violations while declaring blockers', async () => {
    const { baseElement } = renderGame(BEING_ATTACKED, BLOCK_ACTIONS);
    await userEvent.click(screen.getByRole('button', { name: 'Grizzly Bears blocks Goblin Guide 2/2' }));
    expect(await axe(baseElement)).toHaveNoViolations();
  });

  it('has no serious or critical violations with the concede confirmation open', async () => {
    const { baseElement } = renderGame(IN_GAME, MAIN_PHASE_ACTIONS);
    await userEvent.click(screen.getByRole('button', { name: 'More actions' }));
    expect(await axe(baseElement)).toHaveNoViolations();
    await userEvent.click(screen.getByRole('button', { name: 'Concede' }));
    expect(screen.getByRole('dialog', { name: 'Concede game?' })).toBeInTheDocument();
    expect(await axe(baseElement)).toHaveNoViolations();
  });

  it('has no serious or critical violations with a graveyard open', async () => {
    const { baseElement } = renderGame(IN_GAME, MAIN_PHASE_ACTIONS);
    await userEvent.click(screen.getByRole('button', { name: 'Graveyard 1' }));
    expect(screen.getByRole('dialog', { name: 'Your Graveyard' })).toBeInTheDocument();
    expect(await axe(baseElement)).toHaveNoViolations();
  });

  it('has no serious or critical violations during the mulligan', async () => {
    const { baseElement } = renderGame(MULLIGAN, [
      { actionType: LegalActionType.KEEP_HAND },
      { actionType: LegalActionType.MULLIGAN },
    ]);
    await userEvent.click(screen.getByRole('button', { name: /Mountain/ }));
    expect(await axe(baseElement)).toHaveNoViolations();
  });
});
