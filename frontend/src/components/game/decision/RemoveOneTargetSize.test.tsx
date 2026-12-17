import { describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { ChooseObjectsView } from './ChooseObjectsView';
import type { CardInfo } from '@/types/api';

vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => undefined }));
vi.mock('../useCardOracle', () => ({ useCardOracle: () => ({ data: undefined, loading: false }) }));

const MIN_TARGET = '24px';
const BEARS: CardInfo = { objectId: 2, name: 'Grizzly Bears', oracleId: 'oracle-bears', cardTypes: ['Creature'], manaValue: 2 };

describe('the remove-one button (WCAG 2.5.8)', () => {
  it('is 24 by 24 pixels', async () => {
    render(
      <ChooseObjectsView
        decision={{ min: 2, max: 2, revealHidden: false, allowRepeats: true, cards: [BEARS], legalTargets: [{ object: { objectId: BEARS.objectId } }] }}
        players={[]}
        submitting={false}
        onAnswer={vi.fn()}
      />,
    );
    await userEvent.click(screen.getByRole('button', { name: /^Grizzly Bears/ }));

    const remove = screen.getByRole('button', { name: 'Remove one Grizzly Bears' });
    expect(remove.style.width).toBe(MIN_TARGET);
    expect(remove.style.height).toBe(MIN_TARGET);
  });
});
