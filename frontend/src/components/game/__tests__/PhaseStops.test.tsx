import { describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { PhaseIndicator } from '../PhaseIndicator';
import { GamePhase, GameStatus } from '@/types/enums';

describe('PhaseIndicator stops', () => {
  it('passes until a clicked phase', async () => {
    const user = userEvent.setup();
    const onPassUntilPhase = vi.fn();
    render(
      <PhaseIndicator
        currentStatus={GameStatus.IN_PROGRESS}
        currentPhase={GamePhase.UPKEEP}
        onPassUntilPhase={onPassUntilPhase}
      />,
    );

    await user.click(screen.getByRole('button', { name: 'End Step' }));

    expect(onPassUntilPhase).toHaveBeenCalledWith(GamePhase.END_STEP);
  });

  it('toggles a stop on shift-click instead of passing', async () => {
    const user = userEvent.setup();
    const onPassUntilPhase = vi.fn();
    const onTogglePhaseStop = vi.fn();
    render(
      <PhaseIndicator
        currentStatus={GameStatus.IN_PROGRESS}
        currentPhase={GamePhase.UPKEEP}
        onPassUntilPhase={onPassUntilPhase}
        onTogglePhaseStop={onTogglePhaseStop}
      />,
    );

    await user.keyboard('{Shift>}');
    await user.click(screen.getByRole('button', { name: 'End Step' }));
    await user.keyboard('{/Shift}');

    expect(onTogglePhaseStop).toHaveBeenCalledWith(GamePhase.END_STEP);
    expect(onPassUntilPhase).not.toHaveBeenCalled();
  });

  it('marks saved stops', () => {
    render(
      <PhaseIndicator
        currentStatus={GameStatus.IN_PROGRESS}
        currentPhase={GamePhase.UPKEEP}
        phaseStops={[GamePhase.END_STEP]}
      />,
    );

    expect(screen.getByRole('button', { name: 'End Step' })).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByRole('button', { name: 'Upkeep' })).toHaveAttribute('aria-pressed', 'false');
  });
});
