import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { useUiStore } from '@/stores/uiStore';
import { ChooseNumberView } from './ChooseNumberView';

const DECISION = { min: 0, max: 4 };

describe('ChooseNumberView default', () => {
  beforeEach(() => useUiStore.getState().reset());

  it('starts at the X the player picked while paying', async () => {
    useUiStore.getState().setAnnouncedX(2);
    const onAnswer = vi.fn();
    render(<ChooseNumberView decision={DECISION} submitting={false} onAnswer={onAnswer} />);

    await userEvent.click(screen.getByRole('button', { name: 'Confirm (2)' }));

    expect(onAnswer).toHaveBeenCalledWith(2);
    expect(useUiStore.getState().announcedX).toBeNull();
  });

  it('keeps the start inside the allowed range', () => {
    useUiStore.getState().setAnnouncedX(9);
    render(<ChooseNumberView decision={DECISION} submitting={false} onAnswer={vi.fn()} />);
    expect(screen.getByRole('button', { name: 'Confirm (4)' })).toBeInTheDocument();
  });

  it('starts at the minimum without a picked X', () => {
    render(<ChooseNumberView decision={DECISION} submitting={false} onAnswer={vi.fn()} />);
    expect(screen.getByRole('button', { name: 'Confirm (0)' })).toBeInTheDocument();
  });
});
