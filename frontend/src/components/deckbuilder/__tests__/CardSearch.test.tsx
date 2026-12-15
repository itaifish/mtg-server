import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { CardSearch } from '../CardSearch';
import type { ImplementedCard } from '@/types/api';

const oracle = vi.hoisted(() => ({ useCardOracle: vi.fn() }));

vi.mock('@/components/game/useCardOracle', () => ({
  useCardOracle: oracle.useCardOracle,
}));

const CARDS: ImplementedCard[] = [
  { name: 'Grizzly Bears', summary: '{1}{G} Creature — Bear 2/2' },
  { name: 'Lightning Bolt', summary: '{R} Instant' },
];

describe('CardSearch', () => {
  beforeEach(() => {
    oracle.useCardOracle.mockReturnValue({
      data: {
        name: 'Lightning Bolt',
        typeLine: 'Instant',
        oracleText: 'Lightning Bolt deals 3 damage to any target.',
        manaCost: '{R}',
        faces: [
          {
            name: 'Lightning Bolt',
            typeLine: 'Instant',
            oracleText: 'Lightning Bolt deals 3 damage to any target.',
            manaCost: '{R}',
            colors: ['RED'],
          },
        ],
      },
      loading: false,
    });
  });

  it('filters the implemented cards as the user types', async () => {
    const user = userEvent.setup();
    render(<CardSearch cards={CARDS} onAdd={vi.fn()} />);

    await user.type(screen.getByLabelText(/card search/i), 'bolt');

    const options = screen.getAllByRole('option');
    expect(options).toHaveLength(1);
    expect(options[0]).toHaveTextContent('Lightning Bolt');
    expect(options[0]).toHaveTextContent('{R} Instant');
  });

  it('shows card text on hover and adds the card on click', async () => {
    const user = userEvent.setup();
    const onAdd = vi.fn();
    render(<CardSearch cards={CARDS} onAdd={onAdd} />);

    await user.type(screen.getByLabelText(/card search/i), 'bolt');
    const option = screen.getByRole('option', { name: /Lightning Bolt/ });
    await user.hover(option);

    expect(screen.getByRole('tooltip')).toHaveTextContent(
      'Lightning Bolt deals 3 damage to any target.',
    );

    await user.click(option);
    expect(onAdd).toHaveBeenCalledWith('Lightning Bolt');
    expect(screen.getByLabelText(/card search/i)).toHaveValue('');
  });

  it('adds the active result with Enter', async () => {
    const user = userEvent.setup();
    const onAdd = vi.fn();
    render(<CardSearch cards={CARDS} onAdd={onAdd} />);

    await user.type(screen.getByLabelText(/card search/i), 'bears{Enter}');

    expect(onAdd).toHaveBeenCalledWith('Grizzly Bears');
  });
});