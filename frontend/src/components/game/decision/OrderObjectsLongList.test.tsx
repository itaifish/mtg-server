import { describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import type { CardInfo } from '@/types/api';
import { OrderObjectsView } from './OrderObjectsView';

function card(objectId: number): CardInfo {
  return { objectId, name: `Card ${objectId}`, oracleId: `oracle-${objectId}`, cardTypes: ['Instant'], manaValue: 1 };
}

const cards = Array.from({ length: 10 }, (_, index) => card(index + 1));
const decision = { objectIds: cards.map((entry) => entry.objectId), cards };

describe('OrderObjectsView with a long list', () => {
  it('says how many cards there are and leaves the listed order one click away', () => {
    render(<OrderObjectsView decision={decision} submitting={false} onAnswer={vi.fn()} />);

    expect(screen.getByText('10 cards. Confirm to keep them as listed, or move the ones you care about.')).toBeInTheDocument();
  });

  it('moves a card straight to the last position', async () => {
    const user = userEvent.setup();
    const onAnswer = vi.fn();
    render(<OrderObjectsView decision={decision} submitting={false} onAnswer={onAnswer} />);

    await user.click(screen.getByRole('button', { name: 'Move Card 1 to last' }));
    await user.click(screen.getByRole('button', { name: 'Confirm Order' }));

    expect(onAnswer).toHaveBeenCalledWith([2, 3, 4, 5, 6, 7, 8, 9, 10, 1]);
  });

  it('moves a card straight to the first position', async () => {
    const user = userEvent.setup();
    const onAnswer = vi.fn();
    render(<OrderObjectsView decision={decision} submitting={false} onAnswer={onAnswer} />);

    await user.click(screen.getByRole('button', { name: 'Move Card 10 to first' }));
    await user.click(screen.getByRole('button', { name: 'Confirm Order' }));

    expect(onAnswer).toHaveBeenCalledWith([10, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
  });
});
