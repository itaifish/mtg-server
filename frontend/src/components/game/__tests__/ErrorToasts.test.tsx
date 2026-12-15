import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, fireEvent, render, screen } from '@testing-library/react';
import { ErrorToasts } from '../ErrorToasts';
import { useToastStore } from '@/stores/toastStore';

describe('ErrorToasts', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    useToastStore.getState().clear();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it('shows an error from the toast store and dismisses it on request', () => {
    useToastStore.getState().showError('That spell cannot be cast.');
    render(<ErrorToasts />);

    expect(screen.getByRole('alert')).toHaveTextContent('That spell cannot be cast.');
    fireEvent.click(screen.getByRole('button', { name: /dismiss error/i }));
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });

  it('dismisses itself after eight seconds', () => {
    useToastStore.getState().showError('Not enough mana.');
    render(<ErrorToasts />);

    act(() => {
      vi.advanceTimersByTime(8000);
    });
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });
});
