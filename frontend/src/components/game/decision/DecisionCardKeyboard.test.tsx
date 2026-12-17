import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, fireEvent, render, screen } from '@testing-library/react';
import { DecisionCard } from './DecisionCard';
import type { CardInfo } from '@/types/api';

vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => undefined }));
vi.mock('../useCardOracle', () => ({
  useCardOracle: () => ({ data: { name: 'Grizzly Bears', typeLine: 'Creature - Bear', oracleText: 'A bear of little text.' }, loading: false }),
}));

const HOVER_DELAY_MS = 200;
const BEARS: CardInfo = { objectId: 2, name: 'Grizzly Bears', oracleId: 'oracle-bears', cardTypes: ['Creature'], manaCost: ['{1}', '{G}'], manaValue: 2 };

describe('a decision card from the keyboard (WCAG 1.4.13, 4.1.2)', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it('describes the focused card with its rules text and drops the text on Escape', () => {
    const onEscape = vi.fn();
    render(
      <div onKeyDown={onEscape}>
        <DecisionCard card={BEARS} selected={false} onSelect={vi.fn()} />
      </div>,
    );
    const card = screen.getByRole('button', { name: /Grizzly Bears/ });
    act(() => card.focus());
    act(() => vi.advanceTimersByTime(HOVER_DELAY_MS));
    expect(card).toHaveAccessibleDescription(/A bear of little text\./);

    fireEvent.keyDown(card, { key: 'Escape' });

    expect(screen.queryByRole('tooltip')).not.toBeInTheDocument();
    expect(card).toHaveFocus();
    expect(onEscape).not.toHaveBeenCalled();
  });
});
