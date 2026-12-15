import { describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/react';
import { EMPTY_POOL, ManaPoolDisplay } from '../ManaPoolDisplay';
import { manaSymbolsForPool } from '../ManaCost';
import { ManaRestriction } from '@/types/models';
import type { ManaPoolInfo } from '@/types/models';

const TEMPLE_POOL: ManaPoolInfo = {
  ...EMPTY_POOL,
  colorless: { unrestricted: 1, restricted: [{ amount: 2, restriction: ManaRestriction.ELDRAZI_SPELL_OR_ABILITY }] },
};

describe('restricted mana on display', () => {
  it('counts restricted mana in the pool', () => {
    render(<ManaPoolDisplay pool={TEMPLE_POOL} />);

    expect(screen.getByText('3')).toBeInTheDocument();
  });

  it('lists the symbol of mana that only restricted mana makes', () => {
    const restrictedOnly: ManaPoolInfo = {
      ...EMPTY_POOL,
      colorless: { unrestricted: 0, restricted: [{ amount: 2, restriction: ManaRestriction.ELDRAZI_SPELL_OR_ABILITY }] },
    };

    expect(manaSymbolsForPool(restrictedOnly)).toEqual(['{C}']);
  });
});
