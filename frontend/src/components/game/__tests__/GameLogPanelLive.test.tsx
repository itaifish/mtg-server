import { describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/react';
import { GameLogPanel } from '../GameLogPanel';
import { useUiStore } from '@/stores/uiStore';
import type { GameLogEntry } from '@/types/api';

const OPENING: GameLogEntry[] = [
  { sequence: 0, text: 'Alice played Mountain' },
  { sequence: 1, text: 'Bob lost 3 life' },
];
const WITH_NEW: GameLogEntry[] = [...OPENING, { sequence: 2, text: 'Bob lost 3 life' }];
const WITH_NEW_EVENT: GameLogEntry[] = [...WITH_NEW, { sequence: 3, text: 'Alice cast Lightning Bolt' }];

describe('GameLogPanel live region', () => {
  it('is a polite additions-only log', () => {
    useUiStore.setState({ showGameLog: true });
    render(<GameLogPanel events={OPENING} />);

    const log = screen.getByRole('log', { name: 'Game events' });
    expect(log).toHaveAttribute('aria-live', 'polite');
    expect(log).toHaveAttribute('aria-relevant', 'additions');
    expect(log).toHaveAttribute('aria-atomic', 'false');
  });

  it('keeps the rows already read when new events arrive', () => {
    useUiStore.setState({ showGameLog: true });
    const { rerender } = render(<GameLogPanel events={OPENING} />);
    const [firstBefore] = screen.getAllByRole('listitem');

    rerender(<GameLogPanel events={WITH_NEW_EVENT} />);

    expect(screen.getAllByRole('listitem')[0]).toBe(firstBefore);
    expect(screen.getAllByRole('listitem')).toHaveLength(3);
    expect(screen.getByText('Bob lost 3 life (x2)')).toBeInTheDocument();
    expect(screen.getByText('Alice cast Lightning Bolt')).toBeInTheDocument();
  });

  it('updates the last row in place when the same line repeats instead of adding a row', () => {
    useUiStore.setState({ showGameLog: true });
    const { rerender } = render(<GameLogPanel events={OPENING} />);
    const rowsBefore = screen.getAllByRole('listitem');

    rerender(<GameLogPanel events={WITH_NEW} />);

    expect(screen.getAllByRole('listitem')).toHaveLength(rowsBefore.length);
    expect(screen.getByText('Bob lost 3 life (x2)')).toBeInTheDocument();
  });

  it('keeps the log mounted while collapsed, so nothing that already happened is read again', () => {
    useUiStore.setState({ showGameLog: false });
    render(<GameLogPanel events={OPENING} />);

    const log = screen.getByRole('log', { hidden: true });
    expect(log).not.toBeVisible();
    expect(log).toHaveAttribute('aria-live', 'polite');
  });
});
