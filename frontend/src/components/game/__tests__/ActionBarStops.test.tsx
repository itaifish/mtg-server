import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { ActionBar } from '../ActionBar';
import { useUiStore } from '@/stores/uiStore';
import { GamePhase, GameStatus, LegalActionType } from '@/types/enums';

const mockSetAutoPass = vi.fn();
const mockPassPriority = vi.fn();

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({
    passPriority: mockPassPriority,
    concede: vi.fn(),
    setAutoPass: mockSetAutoPass,
    isLoading: false,
  }),
}));

describe('ActionBar priority and stops', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useUiStore.setState({ holdPriority: false, autoPassMode: 'NONE', autoPassPriority: false, autoPassStopAtPhase: null });
  });

  it('turns hold priority on and off', async () => {
    const user = userEvent.setup();
    render(
      <ActionBar
        legalActions={[{ actionType: LegalActionType.PASS_PRIORITY }]}
        isMyTurn
        isSubmitting={false}
        onAction={vi.fn()}
        gameStatus={GameStatus.IN_PROGRESS}
      />,
    );

    const toggle = screen.getByRole('button', { name: 'Hold Priority' });
    expect(toggle).toHaveAttribute('aria-pressed', 'false');
    await user.click(toggle);
    expect(useUiStore.getState().holdPriority).toBe(true);
    expect(screen.getByRole('button', { name: 'Holding Priority' })).toHaveAttribute('aria-pressed', 'true');
    await user.click(screen.getByRole('button', { name: 'Holding Priority' }));
    expect(screen.getByRole('button', { name: 'Hold Priority' })).toHaveAttribute('aria-pressed', 'false');
  });

  it('passes until the next configured stop', async () => {
    const user = userEvent.setup();
    const onPassToNextStop = vi.fn();
    render(
      <ActionBar
        legalActions={[{ actionType: LegalActionType.PASS_PRIORITY }]}
        isMyTurn
        isSubmitting={false}
        onAction={vi.fn()}
        gameStatus={GameStatus.IN_PROGRESS}
        nextStopPhase={GamePhase.END_STEP}
        onPassToNextStop={onPassToNextStop}
      />,
    );

    await user.click(screen.getByRole('button', { name: /next stop/i }));
    expect(onPassToNextStop).toHaveBeenCalled();
  });

  it('hides the next stop button when no stop is configured', () => {
    render(
      <ActionBar
        legalActions={[{ actionType: LegalActionType.PASS_PRIORITY }]}
        isMyTurn
        isSubmitting={false}
        onAction={vi.fn()}
        gameStatus={GameStatus.IN_PROGRESS}
        nextStopPhase={null}
      />,
    );

    expect(screen.queryByRole('button', { name: /next stop/i })).not.toBeInTheDocument();
  });
});
