import { beforeEach, describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { GameLogPanel } from '../GameLogPanel';
import { useUiStore } from '@/stores/uiStore';
import type { GameLogEntry } from '@/types/api';

const events: GameLogEntry[] = [
  { sequence: 0, text: 'Alice played Mountain' },
  { sequence: 1, text: 'Alice cast Lightning Bolt targeting Bob' },
  { sequence: 2, text: 'Bob lost 3 life' },
];

describe('GameLogPanel', () => {
  beforeEach(() => {
    useUiStore.setState({ showGameLog: true });
  });

  it('lists the server events in order', () => {
    render(<GameLogPanel events={events} />);

    const items = screen.getAllByRole('listitem');
    expect(items.map((item) => item.textContent)).toEqual([
      'Alice played Mountain',
      'Alice cast Lightning Bolt targeting Bob',
      'Bob lost 3 life',
    ]);
  });

  it('shows an empty message before anything happens', () => {
    render(<GameLogPanel events={[]} />);

    expect(screen.getByText('Nothing has happened yet.')).toBeInTheDocument();
  });

  it('collapses and reopens from its header', async () => {
    const user = userEvent.setup();
    render(<GameLogPanel events={events} />);

    await user.click(screen.getByRole('button', { name: /game log/i }));
    expect(screen.queryByRole('listitem')).not.toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: /game log/i }));
    expect(screen.getAllByRole('listitem')).toHaveLength(3);
  });
});
