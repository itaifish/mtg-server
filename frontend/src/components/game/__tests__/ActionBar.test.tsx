import { describe, it, expect, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { ActionBar } from '../ActionBar';
import { LegalActionType, GameStatus } from '@/types/enums';
import { useUiStore } from '@/stores/uiStore';
import type { LegalAction } from '@/types/models';

vi.mock('@/api/hooks', () => {
  const client = {};
  return { useApiClient: () => client };
});

const mockConcede = vi.fn();

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({
    passPriority: vi.fn(),
    concede: mockConcede,
    isLoading: false,
  }),
}));

describe('ActionBar', () => {
  const baseProps = {
    isMyTurn: true,
    isSubmitting: false,
    onAction: vi.fn(),
  };

  it('renders buttons for legal actions during pregame', () => {
    const actions: LegalAction[] = [
      { actionType: LegalActionType.PASS_PRIORITY },
      { actionType: LegalActionType.KEEP_HAND },
    ];
    render(<ActionBar {...baseProps} legalActions={actions} gameStatus={GameStatus.MULLIGAN} />);
    expect(screen.getByRole('button', { name: /pass priority/i })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /keep hand/i })).toBeInTheDocument();
  });

  it('shows waiting message when not my turn', () => {
    render(<ActionBar {...baseProps} isMyTurn={false} legalActions={[]} gameStatus={GameStatus.IN_PROGRESS} />);
    expect(screen.getByText(/waiting/i)).toBeInTheDocument();
  });

  it('shows pass priority and pass turn when can pass', () => {
    useUiStore.getState().cancelAutoPass();
    const actions: LegalAction[] = [{ actionType: LegalActionType.PASS_PRIORITY }];
    render(<ActionBar {...baseProps} legalActions={actions} gameStatus={GameStatus.IN_PROGRESS} />);
    expect(screen.getByRole('button', { name: /pass priority/i })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /pass turn/i })).toBeInTheDocument();
  });

  it('does not offer a direct concede button during pregame', () => {
    const actions: LegalAction[] = [{ actionType: LegalActionType.CONCEDE }];
    render(<ActionBar {...baseProps} legalActions={actions} gameStatus={GameStatus.MULLIGAN} />);
    expect(screen.queryByRole('button', { name: /concede/i })).not.toBeInTheDocument();
  });

  it('hides concede in menu and asks for confirmation before conceding', async () => {
    const user = userEvent.setup();
    render(<ActionBar {...baseProps} legalActions={[]} gameStatus={GameStatus.IN_PROGRESS} />);
    expect(screen.queryByText(/concede/i)).not.toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'More actions' }));
    await user.click(screen.getByText(/concede/i));

    const dialog = screen.getByRole('dialog', { name: /concede game/i });
    expect(dialog).toHaveTextContent('This cannot be undone.');
    expect(mockConcede).not.toHaveBeenCalled();

    await user.click(screen.getByRole('button', { name: 'Concede' }));
    expect(mockConcede).toHaveBeenCalled();
  });
});
