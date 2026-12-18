import { describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import type { CardInfo } from '@/types/api';
import { OrderObjectsView } from './OrderObjectsView';

function card(objectId: number, name: string): CardInfo {
  return { objectId, name, oracleId: `oracle-${objectId}`, cardTypes: ['Creature'], manaValue: 1 };
}

const bolt = card(1, 'Lightning Bolt');
const bears = card(2, 'Grizzly Bears');
const decision = { objectIds: [bolt.objectId, bears.objectId], cards: [bolt, bears] };

describe('OrderObjectsView', () => {
  it('leaves where the cards go to the server prompt', () => {
    render(<OrderObjectsView decision={decision} submitting={false} onAnswer={vi.fn()} />);

    expect(screen.queryByText(/stack|bottom|top/i)).not.toBeInTheDocument();
  });

  it('sends the order after a move', async () => {
    const user = userEvent.setup();
    const onAnswer = vi.fn();
    render(<OrderObjectsView decision={decision} submitting={false} onAnswer={onAnswer} />);

    await user.click(screen.getByRole('button', { name: 'Move Lightning Bolt down' }));
    await user.click(screen.getByRole('button', { name: 'Confirm Order' }));

    expect(onAnswer).toHaveBeenCalledWith([bears.objectId, bolt.objectId]);
  });
});
