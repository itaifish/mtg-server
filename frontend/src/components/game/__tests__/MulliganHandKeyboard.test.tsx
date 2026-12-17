import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, fireEvent, render, screen } from '@testing-library/react';
import { MulliganHand } from '../MulliganHand';
import type { CardInfo } from '@/types/api';

vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => undefined }));
vi.mock('../useCardOracle', () => ({
  useCardOracle: () => ({ data: { name: 'Lightning Bolt', typeLine: 'Instant', oracleText: 'Lightning Bolt deals 3 damage to any target.' }, loading: false }),
}));

const HOVER_DELAY_MS = 200;
const BOLT: CardInfo = { objectId: 2, name: 'Lightning Bolt', oracleId: 'oracle-bolt', cardTypes: ['Instant'], manaCost: ['{R}'], manaValue: 1 };

describe('the opening hand from the keyboard (WCAG 2.1.1, 1.4.13)', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it('lets a card that cannot be picked take focus, and describes it with its rules text', () => {
    const onToggle = vi.fn();
    render(<MulliganHand cards={[BOLT]} selectedIds={[]} selectable={false} onToggle={onToggle} />);
    const card = screen.getByRole('button', { name: /^Lightning Bolt Mana cost: \{R\}/ });

    expect(card).toBeEnabled();
    expect(card).toHaveAttribute('aria-disabled', 'true');
    act(() => card.focus());
    act(() => vi.advanceTimersByTime(HOVER_DELAY_MS));
    expect(card).toHaveAccessibleDescription(/Lightning Bolt deals 3 damage to any target\./);

    fireEvent.click(card);
    expect(onToggle).not.toHaveBeenCalled();
  });

  it('takes the rules text away on Escape and keeps focus on the card', () => {
    render(<MulliganHand cards={[BOLT]} selectedIds={[]} selectable onToggle={vi.fn()} />);
    const card = screen.getByRole('button', { name: /^Lightning Bolt Mana cost: \{R\}/ });
    act(() => card.focus());
    act(() => vi.advanceTimersByTime(HOVER_DELAY_MS));
    expect(screen.getByRole('tooltip')).toBeInTheDocument();

    fireEvent.keyDown(card, { key: 'Escape' });

    expect(screen.queryByRole('tooltip')).not.toBeInTheDocument();
    expect(card).toHaveFocus();
  });
});
