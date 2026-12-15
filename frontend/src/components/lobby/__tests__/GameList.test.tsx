import { describe, it, expect, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter } from 'react-router-dom';
import type { ReactElement } from 'react';
import { GameList } from '../GameList';
import type { GameSummary } from '@/stores/lobbyStore';

function renderList(list: ReactElement) {
  return render(<MemoryRouter>{list}</MemoryRouter>);
}

describe('GameList', () => {
  it('shows empty message when no games', () => {
    renderList(<GameList games={[]} onJoin={vi.fn()} />);
    expect(screen.getByText(/no open games/i)).toBeInTheDocument();
  });

  it('renders game entries', () => {
    const games: GameSummary[] = [
      { gameId: 'g1', name: 'Game One', format: 'STANDARD', playerCount: 1, status: 'WAITING_FOR_PLAYERS' },
      { gameId: 'g2', name: 'Game Two', format: 'MODERN', playerCount: 2, status: 'IN_PROGRESS' },
    ];
    renderList(<GameList games={games} onJoin={vi.fn()} />);
    expect(screen.getByText('Game One')).toBeInTheDocument();
    expect(screen.getByText('Game Two')).toBeInTheDocument();
  });

  it('shows Join button only for waiting games', () => {
    const games: GameSummary[] = [
      { gameId: 'g1', name: 'Game One', format: 'STANDARD', playerCount: 1, status: 'WAITING_FOR_PLAYERS' },
      { gameId: 'g2', name: 'Game Two', format: 'MODERN', playerCount: 2, status: 'IN_PROGRESS' },
    ];
    renderList(<GameList games={games} onJoin={vi.fn()} />);
    const joinButtons = screen.getAllByText('Join');
    expect(joinButtons).toHaveLength(1);
  });

  it('calls onJoin with gameId', async () => {
    const user = userEvent.setup();
    const onJoin = vi.fn();
    const games: GameSummary[] = [
      { gameId: 'g1', name: 'Game One', format: 'STANDARD', playerCount: 1, status: 'WAITING_FOR_PLAYERS' },
    ];
    renderList(<GameList games={games} onJoin={onJoin} />);
    await user.click(screen.getByText('Join'));
    expect(onJoin).toHaveBeenCalledWith('g1');
  });
});
