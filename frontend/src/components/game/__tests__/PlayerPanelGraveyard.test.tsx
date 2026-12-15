import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import type { PlayerInfo } from '@/types/models';
import { PlayerPanel } from '../PlayerPanel';

const PLAYER = { playerId: 'bob', name: 'Bob', lifeTotal: 20, handSize: 6, librarySize: 52, energy: 0, poisonCounters: 0 } as PlayerInfo;

describe('PlayerPanel graveyard', () => {
  it('labels each count in words', () => {
    render(<PlayerPanel player={PLAYER} isActive={false} />);
    expect(screen.getByTitle('Cards in hand')).toHaveTextContent('Hand 6');
    expect(screen.getByTitle('Cards in library')).toHaveTextContent('Library 52');
  });

  it('opens the graveyard from its count', async () => {
    const onShowGraveyard = vi.fn();
    render(<PlayerPanel player={PLAYER} isActive={false} graveyardSize={3} onShowGraveyard={onShowGraveyard} />);
    await userEvent.click(screen.getByRole('button', { name: 'Graveyard 3' }));
    expect(onShowGraveyard).toHaveBeenCalled();
  });
});
