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
  it('says the first row goes on the stack first and resolves last', () => {
    render(<OrderObjectsView decision={decision} submitting={false} onAnswer={vi.fn()} />);

    expect(screen.getByText('Put them in order. The first one goes on the stack first, so it resolves last.')).toBeInTheDocument();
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
