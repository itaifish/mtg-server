import { afterEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter } from 'react-router-dom';
import { COPIED_LABEL, COPY_FAILED_LABEL, WatchLinkField } from '../WatchLinkField';
import { GameList } from '../GameList';
import type { GameSummary } from '@/stores/lobbyStore';

const GAMES: GameSummary[] = [
  { gameId: 'g1', name: 'Game One', format: 'MODERN', playerCount: 1, status: 'WAITING_FOR_PLAYERS' },
  { gameId: 'g2', name: 'Game Two', format: 'MODERN', playerCount: 2, status: 'IN_PROGRESS' },
];

describe('watch links in the lobby', () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('gives every listed game a Watch link to its spectator route', () => {
    render(<MemoryRouter><GameList games={GAMES} onJoin={vi.fn()} /></MemoryRouter>);

    expect(screen.getByRole('link', { name: 'Watch Game One' })).toHaveAttribute('href', '/games/g1/watch');
    expect(screen.getByRole('link', { name: 'Watch Game Two' })).toHaveAttribute('href', '/games/g2/watch');
  });

  it('shows the full watch link in the waiting room and copies it', async () => {
    const user = userEvent.setup();
    const writeText = vi.spyOn(navigator.clipboard, 'writeText').mockResolvedValue();
    render(<WatchLinkField gameId="g1" />);

    const url = `${window.location.origin}/games/g1/watch`;
    expect(screen.getByLabelText('Watch link')).toHaveValue(url);
    await user.click(screen.getByRole('button', { name: 'Copy watch link' }));

    expect(writeText).toHaveBeenCalledWith(url);
    expect(await screen.findByRole('button', { name: COPIED_LABEL })).toBeInTheDocument();
  });

  it('asks for a manual copy when the clipboard refuses', async () => {
    const user = userEvent.setup();
    vi.spyOn(navigator.clipboard, 'writeText').mockRejectedValue(new Error('denied'));
    render(<WatchLinkField gameId="g1" />);

    await user.click(screen.getByRole('button', { name: 'Copy watch link' }));

    expect(await screen.findByRole('button', { name: COPY_FAILED_LABEL })).toBeInTheDocument();
  });
});
