import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, render, screen } from '@testing-library/react';
import { DecisionCard } from './DecisionCard';
import type { CardInfo } from '@/types/api';

vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => undefined }));
vi.mock('../useCardOracle', () => ({
  useCardOracle: () => ({ data: { name: 'Xenagos, God of Revels', typeLine: 'Legendary Enchantment Creature', oracleText: 'Indestructible' }, loading: false }),
}));

const HOVER_DELAY_MS = 200;
const XENAGOS: CardInfo = { objectId: 5, name: 'Xenagos, God of Revels', oracleId: 'oracle-xenagos', cardTypes: ['Creature'], manaCost: ['{3}', '{R}', '{G}'], manaValue: 5 };
const FOCUS_VISIBLE = ':focus-visible';

function focusRing(shown: boolean) {
  const matches = Element.prototype.matches;
  return vi.spyOn(Element.prototype, 'matches').mockImplementation(function (this: Element, selector: string) {
    return selector === FOCUS_VISIBLE ? shown : matches.call(this, selector);
  });
}

describe('a decision card that a dialog focuses after a click', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  it('keeps its text for a screen reader and shows no tooltip over the other cards', () => {
    focusRing(false);
    render(<DecisionCard card={XENAGOS} selected={false} onSelect={vi.fn()} />);
    const card = screen.getByRole('button', { name: /Xenagos/ });

    act(() => card.focus());
    act(() => vi.advanceTimersByTime(HOVER_DELAY_MS));

    expect(card).toHaveAccessibleDescription(/Indestructible/);
    expect(screen.queryByRole('tooltip', { hidden: true })).not.toBeInTheDocument();
  });

  it('shows the tooltip when the focus came from the keyboard', () => {
    focusRing(true);
    render(<DecisionCard card={XENAGOS} selected={false} onSelect={vi.fn()} />);
    const card = screen.getByRole('button', { name: /Xenagos/ });

    act(() => card.focus());
    act(() => vi.advanceTimersByTime(HOVER_DELAY_MS));

    expect(screen.getByRole('tooltip', { hidden: true })).toHaveTextContent('Indestructible');
  });
});
