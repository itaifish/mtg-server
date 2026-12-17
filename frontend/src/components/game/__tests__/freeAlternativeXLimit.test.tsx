import { describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import { CastWay } from '@/types/enums';
import { freeAlternativeXLimit } from '../alternativeCost';
import { CastChoicesPanel, FREE_COST_X_NOTE } from '../CastChoicesPanel';

const PITCH = { castWay: CastWay.PITCH, manaCost: [] };
const WARP = { castWay: CastWay.WARP, manaCost: ['{1}', '{U}'] };

describe('freeAlternativeXLimit', () => {
  it('lets X reach the largest mana value in hand when a pitch cost is listed', () => {
    expect(freeAlternativeXLimit([PITCH], [2, 4, 7])).toBe(7);
  });

  it('adds nothing when every alternative cost needs mana or the hand is empty', () => {
    expect(freeAlternativeXLimit([WARP], [2, 4])).toBe(0);
    expect(freeAlternativeXLimit([PITCH], [])).toBe(0);
  });
});

describe('CastChoicesPanel with a pitch cost', () => {
  it('says how far mana pays X and how far the pitch cost allows it', () => {
    render(
      <CastChoicesPanel
        cardName="Disrupting Shoal"
        manaCost={['{X}', '{U}', '{U}']}
        x={{ value: 0, max: 2, payableMax: 0 }}
        onXChange={vi.fn()}
        onPhyrexianLifeChange={vi.fn()}
        onContinue={vi.fn()}
        onCancel={vi.fn()}
      />,
    );
    expect(screen.getByText(/pay for X up to 0\./)).toHaveTextContent(`${FREE_COST_X_NOTE} 2.`);
  });
});
