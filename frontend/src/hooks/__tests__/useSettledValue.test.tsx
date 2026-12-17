import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, render, screen } from '@testing-library/react';
import { ANNOUNCE_SETTLE_MS, useSettledValue } from '../useSettledValue';

function Settled({ value }: { value: string }) {
  return <output>{useSettledValue(value)}</output>;
}

const ALMOST_SETTLED_MS = ANNOUNCE_SETTLE_MS - 1;

describe('useSettledValue', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it('returns the first value at once', () => {
    render(<Settled value="first" />);
    expect(screen.getByRole('status')).toHaveTextContent('first');
  });

  it('keeps the old value until the new one has stayed for the whole delay', () => {
    const { rerender } = render(<Settled value="first" />);
    rerender(<Settled value="second" />);
    act(() => vi.advanceTimersByTime(ALMOST_SETTLED_MS));
    expect(screen.getByRole('status')).toHaveTextContent('first');
    act(() => vi.advanceTimersByTime(1));
    expect(screen.getByRole('status')).toHaveTextContent('second');
  });

  it('never shows a value that changes back before the delay ends', () => {
    const { rerender } = render(<Settled value="first" />);
    rerender(<Settled value="passing by" />);
    act(() => vi.advanceTimersByTime(ALMOST_SETTLED_MS));
    rerender(<Settled value="first" />);
    act(() => vi.advanceTimersByTime(ANNOUNCE_SETTLE_MS));
    expect(screen.getByRole('status')).toHaveTextContent('first');
  });
});
