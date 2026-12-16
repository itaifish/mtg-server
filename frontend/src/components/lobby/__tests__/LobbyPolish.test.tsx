import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter } from 'react-router-dom';
import { LobbyPage } from '../LobbyPage';
import { WaitingRoom } from '../WaitingRoom';
import { rememberDeckName } from '../deckNames';
import { useLobbyStore } from '@/stores/lobbyStore';
import type { GameSummary } from '@/stores/lobbyStore';
import { useGameStore } from '@/stores/gameStore';
import { GameFormat, GameStatus } from '@/types/enums';

const listGames = vi.fn();
const joinGame = vi.fn();
vi.mock('@/api/hooks', () => {
  const client = { listGames: (...args: unknown[]) => listGames(...args), joinGame: (...args: unknown[]) => joinGame(...args) };
  return { useApiClient: () => client };
});

const GAMES: GameSummary[] = [
  { gameId: 'g1', name: 'Modern night', format: GameFormat.MODERN, playerCount: 1, status: GameStatus.WAITING_FOR_PLAYERS },
  { gameId: 'g2', name: 'Pauper cube', format: GameFormat.PAUPER, playerCount: 1, status: GameStatus.WAITING_FOR_PLAYERS },
];

function renderLobby(path = '/') {
  return render(<MemoryRouter initialEntries={[path]}><LobbyPage /></MemoryRouter>);
}

describe('lobby polish', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    localStorage.clear();
    useLobbyStore.getState().reset();
    useGameStore.getState().reset();
    useGameStore.setState({ fetchGameState: vi.fn() });
    listGames.mockResolvedValue({ games: GAMES });
  });

  it('opens the join screen for the game in an invite link', async () => {
    renderLobby('/?join=g1');

    const dialog = await screen.findByRole('dialog', { name: /join game/i });
    expect(await within(dialog).findByText('Joining Modern night')).toBeInTheDocument();
  });

  it('names the game by id when the invite points past the listed page', async () => {
    renderLobby('/?join=elsewhere');

    const dialog = await screen.findByRole('dialog', { name: /join game/i });
    expect(within(dialog).getByText('Joining game elsewhere')).toBeInTheDocument();
  });

  it('shows why a join failed inside the join screen', async () => {
    const user = userEvent.setup();
    joinGame.mockRejectedValue(new Error('Game is full'));
    renderLobby('/?join=g1');

    const dialog = await screen.findByRole('dialog', { name: /join game/i });
    await user.type(within(dialog).getByLabelText(/player name/i), 'Bob');
    await user.type(within(dialog).getByLabelText(/paste a decklist/i), '4 Mountain');
    await user.click(within(dialog).getByRole('button', { name: 'Join' }));

    expect(await within(dialog).findByRole('alert')).toHaveTextContent('Could not join: Game is full');
  });

  it('filters the list by format and clears the filter', async () => {
    const user = userEvent.setup();
    renderLobby();
    await screen.findByText('Pauper cube');

    await user.selectOptions(screen.getByLabelText('Game format'), GameFormat.MODERN);
    expect(screen.queryByText('Pauper cube')).not.toBeInTheDocument();
    expect(screen.getByText('Modern night')).toBeInTheDocument();

    await user.selectOptions(screen.getByLabelText('Game format'), GameFormat.LEGACY);
    expect(screen.getByText('No games match the filters.')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Clear filters' }));
    expect(screen.getByText('Pauper cube')).toBeInTheDocument();
  });

  it('sorts the list by name', async () => {
    const user = userEvent.setup();
    listGames.mockResolvedValue({ games: [...GAMES].reverse() });
    renderLobby();
    await screen.findByText('Pauper cube');

    await user.selectOptions(screen.getByLabelText('Sort games'), 'name');

    const names = screen.getAllByRole('button', { name: /^Join / }).map((b) => b.getAttribute('aria-label'));
    expect(names).toEqual(['Join Modern night', 'Join Pauper cube']);
  });

  it('shows the format and the deck this browser brought', async () => {
    rememberDeckName('g1', 'Boros Energy');
    renderLobby();

    expect(await screen.findByText(/Modern · 1 of 2 players · Waiting for an opponent · Your deck: Boros Energy/)).toBeInTheDocument();
  });

  it('says the list is loading before the first answer', () => {
    listGames.mockReturnValue(new Promise(() => {}));
    renderLobby();
    expect(screen.getByText('Loading games...')).toBeInTheDocument();
  });

  it('says the list failed to load and retries on request', async () => {
    const user = userEvent.setup();
    listGames.mockRejectedValueOnce(new Error('Network error'));
    renderLobby();

    expect(await screen.findByRole('alert')).toHaveTextContent('Could not load the game list: Network error.');
    await user.click(screen.getByRole('button', { name: 'Retry now' }));

    await waitFor(() => expect(screen.queryByRole('alert')).not.toBeInTheDocument());
    expect(screen.getByText('Modern night')).toBeInTheDocument();
  });

  it('gives the waiting room an invite link', () => {
    useLobbyStore.setState({ gameId: 'g1', playerId: 'p1' });
    render(<MemoryRouter><WaitingRoom /></MemoryRouter>);

    expect(screen.getByLabelText('Invite link')).toHaveValue(`${window.location.origin}/?join=g1`);
    expect(screen.getByRole('button', { name: 'Copy invite link' })).toBeInTheDocument();
  });
});
