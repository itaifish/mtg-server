import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter } from 'react-router-dom';
import { ResumeGames, SAVED_GAMES_HELP } from '../ResumeGames';
import { useLobbyStore } from '@/stores/lobbyStore';
import type { SavedGame } from '@/stores/lobbyStore';
import { GameStatus } from '@/types/enums';

const navigate = vi.fn();
const client = {};

vi.mock('@/api/hooks', () => ({ useApiClient: () => client }));
vi.mock('react-router-dom', async () => {
  const actual = await vi.importActual('react-router-dom');
  return { ...actual, useNavigate: () => navigate };
});

const SAVED: SavedGame = {
  gameId: 'g1', playerId: 'p1', playerName: 'Alice', opponentNames: ['Bob'], status: GameStatus.IN_PROGRESS, turnNumber: 5,
};

function renderPanel() {
  return render(<MemoryRouter><ResumeGames /></MemoryRouter>);
}

describe('ResumeGames', () => {
  beforeEach(() => {
    navigate.mockReset();
    useLobbyStore.getState().reset();
    useLobbyStore.setState({
      loadSavedGames: vi.fn().mockResolvedValue(undefined),
      resumeGame: vi.fn().mockResolvedValue(GameStatus.IN_PROGRESS),
      forgetSavedGames: vi.fn(),
    });
  });

  it('checks the saved games when it opens', () => {
    renderPanel();
    expect(useLobbyStore.getState().loadSavedGames).toHaveBeenCalledWith(client);
  });

  it('lists each saved game with its opponent and turn', () => {
    useLobbyStore.setState({ savedGames: [SAVED] });
    renderPanel();
    expect(screen.getByText('Alice')).toBeInTheDocument();
    expect(screen.getByText(/vs Bob/)).toHaveTextContent('turn 5');
  });

  it('returns to the game in one click', async () => {
    useLobbyStore.setState({ savedGames: [SAVED] });
    renderPanel();

    await userEvent.click(screen.getByRole('button', { name: 'Resume as Alice' }));

    expect(useLobbyStore.getState().resumeGame).toHaveBeenCalledWith(client, SAVED);
    await waitFor(() => expect(navigate).toHaveBeenCalledWith('/game/g1'));
  });

  it('stays in the lobby for a game still waiting for players', async () => {
    useLobbyStore.setState({ savedGames: [SAVED], resumeGame: vi.fn().mockResolvedValue(GameStatus.WAITING_FOR_PLAYERS) });
    renderPanel();

    await userEvent.click(screen.getByRole('button', { name: 'Resume as Alice' }));

    await waitFor(() => expect(useLobbyStore.getState().resumeGame).toHaveBeenCalled());
    expect(navigate).not.toHaveBeenCalled();
  });

  it('does not leave the lobby when the seat is gone', async () => {
    useLobbyStore.setState({ savedGames: [SAVED], resumeGame: vi.fn().mockResolvedValue(null) });
    renderPanel();

    await userEvent.click(screen.getByRole('button', { name: 'Resume as Alice' }));

    await waitFor(() => expect(useLobbyStore.getState().resumeGame).toHaveBeenCalled());
    expect(navigate).not.toHaveBeenCalled();
  });

  it('shows the notice and dismisses it', async () => {
    useLobbyStore.setState({ notice: 'It was removed from this browser.' });
    renderPanel();

    expect(screen.getByRole('alert')).toHaveTextContent('It was removed from this browser.');
    await userEvent.click(screen.getByRole('button', { name: /dismiss/i }));
    expect(useLobbyStore.getState().notice).toBeNull();
  });

  it('explains the shared computer trade-off and forgets saved games', async () => {
    renderPanel();

    expect(screen.getByText(SAVED_GAMES_HELP)).toBeInTheDocument();
    expect(SAVED_GAMES_HELP).toMatch(/shared computer/);
    await userEvent.click(screen.getByRole('button', { name: 'Forget saved games' }));
    expect(useLobbyStore.getState().forgetSavedGames).toHaveBeenCalled();
  });

  it('says when there is nothing to resume', () => {
    renderPanel();
    expect(screen.getByText('No saved games in this browser.')).toBeInTheDocument();
  });
});
