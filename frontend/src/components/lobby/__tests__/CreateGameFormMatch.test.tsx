import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { CreateGameForm } from '../CreateGameForm';
import { useLobbyStore } from '@/stores/lobbyStore';
import { MatchLength } from '@/types/enums';

vi.mock('@/api/hooks', () => {
  const client = {};
  return { useApiClient: () => client };
});

describe('CreateGameForm match length', () => {
  beforeEach(() => {
    useLobbyStore.setState({ playerName: 'Test Player', isCreating: false, error: null });
  });

  it('creates the first game of a best-of-three match', async () => {
    const user = userEvent.setup();
    const createGame = vi.fn();
    useLobbyStore.setState({ createGame });
    render(<CreateGameForm />);
    await user.type(screen.getByLabelText('Game Name'), 'My Match');
    await user.type(screen.getByLabelText('Or paste a decklist'), '4 Lightning Bolt');
    await user.selectOptions(screen.getByLabelText('Match'), MatchLength.BEST_OF_THREE);
    await user.click(screen.getByRole('button', { name: /create game/i }));

    expect(createGame).toHaveBeenCalledWith(
      expect.anything(),
      'MODERN',
      'My Match',
      'Test Player',
      [{ count: 4, cardName: 'Lightning Bolt' }],
      [],
      undefined,
      MatchLength.BEST_OF_THREE,
    );
  });
});
