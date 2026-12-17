import { describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { ActionBar, CONCEDE_MATCH_GAME_MESSAGE } from '../ActionBar';
import { GameStatus } from '@/types/enums';

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({ passPriority: vi.fn(), concede: vi.fn(), setAutoPass: vi.fn(), isLoading: false }),
}));

async function openConcede() {
  await userEvent.click(screen.getByRole('button', { name: 'More actions' }));
  await userEvent.click(screen.getByRole('button', { name: 'Concede' }));
  return screen.getByRole('dialog', { name: 'Concede game?' });
}

describe('ActionBar concede in a match', () => {
  it('says the match goes on after a conceded game', async () => {
    render(<ActionBar legalActions={[]} isMyTurn isSubmitting={false} onAction={vi.fn()} gameStatus={GameStatus.IN_PROGRESS} inMatch />);

    expect(await openConcede()).toHaveTextContent(CONCEDE_MATCH_GAME_MESSAGE);
  });

  it('says the opponent wins outside a match', async () => {
    render(<ActionBar legalActions={[]} isMyTurn isSubmitting={false} onAction={vi.fn()} gameStatus={GameStatus.IN_PROGRESS} />);

    expect(await openConcede()).toHaveTextContent('your opponent will win');
  });
});
