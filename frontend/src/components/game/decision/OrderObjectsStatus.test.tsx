import { describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { OrderObjectsView } from './OrderObjectsView';
import type { CardInfo } from '@/types/api';

vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => undefined }));

const BOLT: CardInfo = { objectId: 1, name: 'Lightning Bolt', oracleId: 'oracle-bolt', cardTypes: ['Instant'], manaValue: 1 };
const BEARS: CardInfo = { objectId: 2, name: 'Grizzly Bears', oracleId: 'oracle-bears', cardTypes: ['Creature'], manaValue: 2 };
const SHOCK: CardInfo = { objectId: 3, name: 'Shock', oracleId: 'oracle-shock', cardTypes: ['Instant'], manaValue: 1 };

describe('ordering cards (WCAG 4.1.3)', () => {
  it('says where a card went after a move', async () => {
    render(
      <OrderObjectsView
        decision={{ objectIds: [BOLT.objectId, BEARS.objectId, SHOCK.objectId], cards: [BOLT, BEARS, SHOCK] }}
        submitting={false}
        onAnswer={vi.fn()}
      />,
    );
    expect(screen.getByRole('status')).toBeEmptyDOMElement();

    await userEvent.click(screen.getByRole('button', { name: 'Move Shock up' }));
    expect(screen.getByRole('status')).toHaveTextContent('Shock is now 2 of 3.');

    await userEvent.click(screen.getByRole('button', { name: 'Move Lightning Bolt down' }));
    expect(screen.getByRole('status')).toHaveTextContent('Lightning Bolt is now 2 of 3.');
  });
});
