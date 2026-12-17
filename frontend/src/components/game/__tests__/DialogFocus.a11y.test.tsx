import { beforeEach, describe, expect, it, vi } from 'vitest';
import { act, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import type { UserEvent } from '@testing-library/user-event';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { GamePage } from '../GamePage';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useToastStore } from '@/stores/toastStore';
import { useUiStore } from '@/stores/uiStore';
import { GameStatus } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction } from '@/types/models';
import { GAME_ID, IN_GAME, MAIN_PHASE_ACTIONS, ME } from './gameA11yFixtures';

vi.mock('@/api/hooks', () => {
  const client = {};
  return { useApiClient: () => client };
});
vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => undefined }));
vi.mock('../useCardOracle', () => ({ useCardOracle: () => ({ data: undefined, loading: false }) }));

/** WCAG 2.1.2: more presses of Tab than a dialog has controls, so focus that leaves the dialog shows up. */
const TABS_AROUND = 12;

const FINISHED: GetGameStateResponse = {
  ...IN_GAME,
  status: GameStatus.FINISHED,
  stack: [],
  players: [IN_GAME.players[0], { ...IN_GAME.players[1], lifeTotal: 0, hasLost: true }],
};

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

async function expectTabStaysInside(user: UserEvent, dialog: HTMLElement) {
  for (let presses = 0; presses < TABS_AROUND; presses += 1) {
    await user.tab();
    expect(dialog).toContainElement(document.activeElement as HTMLElement);
  }
  for (let presses = 0; presses < TABS_AROUND; presses += 1) {
    await user.tab({ shift: true });
    expect(dialog).toContainElement(document.activeElement as HTMLElement);
  }
}

describe('dialog focus (WCAG 2.4.3, 2.1.2)', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useUiStore.setState({ autoPassWhenIdle: false });
    useToastStore.getState().clear();
    useLobbyStore.setState({ gameId: GAME_ID, playerId: ME });
    useGameStore.setState({ startPolling: vi.fn(), stopPolling: vi.fn(), submitAction: vi.fn().mockResolvedValue(undefined) });
  });

  it('keeps Tab inside the concede confirmation and gives focus back to More actions on Escape', async () => {
    const user = userEvent.setup();
    renderGame(IN_GAME, MAIN_PHASE_ACTIONS);
    const more = screen.getByRole('button', { name: 'More actions' });
    more.focus();
    await user.keyboard('{Enter}');
    expect(screen.getByRole('button', { name: 'Concede' })).toHaveFocus();
    await user.keyboard('{Enter}');

    const dialog = screen.getByRole('dialog', { name: 'Concede game?' });
    expect(dialog).toContainElement(document.activeElement as HTMLElement);
    await expectTabStaysInside(user, dialog);

    await user.keyboard('{Escape}');
    expect(screen.queryByRole('dialog', { name: 'Concede game?' })).not.toBeInTheDocument();
    expect(more).toHaveFocus();
  });

  it('keeps Tab inside the graveyard and gives focus back to the button that opened it', async () => {
    const user = userEvent.setup();
    renderGame(IN_GAME, MAIN_PHASE_ACTIONS);
    const opener = screen.getByRole('button', { name: 'Graveyard 1' });
    opener.focus();
    await user.keyboard('{Enter}');

    const dialog = screen.getByRole('dialog', { name: 'Your Graveyard' });
    expect(dialog).toContainElement(document.activeElement as HTMLElement);
    await expectTabStaysInside(user, dialog);

    await user.keyboard('{Escape}');
    expect(screen.queryByRole('dialog', { name: 'Your Graveyard' })).not.toBeInTheDocument();
    expect(opener).toHaveFocus();
  });

  it('moves focus to the Game Over heading and keeps Tab inside the overlay', async () => {
    const user = userEvent.setup();
    renderGame(FINISHED, []);

    const dialog = screen.getByRole('dialog', { name: 'Game over' });
    expect(within(dialog).getByRole('heading', { name: 'Game Over' })).toHaveFocus();
    await user.tab({ shift: true });
    expect(within(dialog).getByRole('button', { name: 'Back to Lobby' })).toHaveFocus();
    await expectTabStaysInside(user, dialog);
  });

  it('moves focus into a decision when the game asks one and keeps it on the page when it is answered', () => {
    renderGame(IN_GAME, MAIN_PHASE_ACTIONS);
    screen.getByRole('button', { name: 'Pass Priority' }).focus();

    act(() => {
      useGameStore.setState({
        gameState: { ...IN_GAME, actionCount: 8, pendingDecision: { playerId: ME, prompt: 'Pay 2 life?', decision: { yesNo: {} } } },
        legalActions: [],
      });
    });
    const question = screen.getByRole('dialog', { name: 'Game decision' });
    expect(question).toContainElement(document.activeElement as HTMLElement);
    expect(question).toHaveAccessibleDescription('Pay 2 life?');

    act(() => {
      useGameStore.setState({ gameState: { ...IN_GAME, actionCount: 9 }, legalActions: [] });
    });
    expect(screen.queryByRole('dialog', { name: 'Game decision' })).not.toBeInTheDocument();
    expect(document.activeElement).not.toBe(document.body);
  });
});
