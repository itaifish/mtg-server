import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import {
  formatRemaining,
  remainingSeconds,
  SideboardingCountdown,
} from '../sideboardingCountdown';

const START = Date.parse('2026-12-16T12:00:00.000Z');
const DEADLINE = '2026-12-16T12:01:05.000Z';

describe('remainingSeconds', () => {
  it('rounds a part second up', () => {
    expect(remainingSeconds(DEADLINE, START)).toBe(65);
    expect(remainingSeconds(DEADLINE, START + 1)).toBe(65);
    expect(remainingSeconds(DEADLINE, START + 1000)).toBe(64);
  });

  it('never goes below zero', () => {
    expect(remainingSeconds(DEADLINE, START + 70_000)).toBe(0);
  });

  it('treats an unreadable deadline as no time left', () => {
    expect(remainingSeconds('not a date', START)).toBe(0);
  });
});

describe('formatRemaining', () => {
  it('pads the seconds', () => {
    expect(formatRemaining(65)).toBe('01:05');
    expect(formatRemaining(9)).toBe('00:09');
  });
});

describe('SideboardingCountdown', () => {
  it('shows the time until the deadline', () => {
    render(<SideboardingCountdown deadline={new Date(Date.now() + 65_000).toISOString()} />);

    expect(screen.getByRole('timer')).toHaveTextContent(/01:0[45]/);
  });

  it('says when the time ran out', () => {
    render(<SideboardingCountdown deadline={new Date(Date.now() - 1000).toISOString()} />);

    expect(screen.getByRole('timer')).toHaveTextContent('Sideboarding time ran out.');
  });
});