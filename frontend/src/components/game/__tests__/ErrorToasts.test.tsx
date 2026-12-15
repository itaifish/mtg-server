import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, fireEvent, render, screen } from '@testing-library/react';
import { ErrorToasts } from '../ErrorToasts';

describe('ErrorToasts', () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it('shows the server error and dismisses on request', () => {
    const onDismiss = vi.fn();
    render(<ErrorToasts message="That spell cannot be cast." onDismiss={onDismiss} />);

    expect(screen.getByRole('alert')).toHaveTextContent('That spell cannot be cast.');
    fireEvent.click(screen.getByRole('button', { name: /dismiss error/i }));
    expect(onDismiss).toHaveBeenCalled();
  });

  it('dismisses itself after a few seconds', () => {
    const onDismiss = vi.fn();
    render(<ErrorToasts message="Not enough mana." onDismiss={onDismiss} />);

    act(() => {
      vi.advanceTimersByTime(8000);
    });
    expect(onDismiss).toHaveBeenCalled();
  });
});