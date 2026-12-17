import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, fireEvent, render, screen } from '@testing-library/react';
import { ErrorToasts } from '../ErrorToasts';
import { useToastStore } from '@/stores/toastStore';

const AUTO_DISMISS_MS = 8000;
const MESSAGE = 'That land is tapped.';

describe('ErrorToasts timing (WCAG 2.2.1)', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    useToastStore.getState().clear();
  });
  afterEach(() => vi.useRealTimers());

  it('keeps a toast while the pointer rests on it, and starts the time again when the pointer leaves', () => {
    act(() => useToastStore.getState().showError(MESSAGE));
    render(<ErrorToasts />);
    const toast = screen.getByRole('alert');

    fireEvent.mouseEnter(toast);
    act(() => vi.advanceTimersByTime(AUTO_DISMISS_MS));
    expect(screen.getByText(MESSAGE)).toBeInTheDocument();

    fireEvent.mouseLeave(toast);
    act(() => vi.advanceTimersByTime(AUTO_DISMISS_MS));
    expect(screen.queryByText(MESSAGE)).not.toBeInTheDocument();
  });

  it('keeps a toast while focus is on its dismiss button', () => {
    act(() => useToastStore.getState().showError(MESSAGE));
    render(<ErrorToasts />);

    act(() => screen.getByRole('button', { name: 'Dismiss error' }).focus());
    act(() => vi.advanceTimersByTime(AUTO_DISMISS_MS));

    expect(screen.getByText(MESSAGE)).toBeInTheDocument();
  });
});
