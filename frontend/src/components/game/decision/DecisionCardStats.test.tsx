import { describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import { DecisionCard } from './DecisionCard';
import type { CardInfo } from '@/types/api';

vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => undefined }));
vi.mock('../useCardOracle', () => ({ useCardOracle: () => ({ data: undefined, loading: false }) }));

const ARCHAEOLOGIST: CardInfo = {
  objectId: 4, name: 'Fallaji Archaeologist', oracleId: 'oracle-archaeologist', cardTypes: ['Creature'],
  manaCost: ['{1}', '{U}'], manaValue: 2, effectivePower: 1, effectiveToughness: 4,
};

const SPELL_SNARE: CardInfo = {
  objectId: 5, name: 'Spell Snare', oracleId: 'oracle-snare', cardTypes: ['Instant'], manaCost: ['{U}'], manaValue: 1,
};

describe('a decision card for a creature', () => {
  it('shows the power and toughness it has now, so dividing damage shows what is lethal', () => {
    render(<DecisionCard card={ARCHAEOLOGIST} selected={false} onSelect={vi.fn()} />);
    expect(screen.getByRole('button', { name: /Fallaji Archaeologist 1\/4/ })).toBeInTheDocument();
  });

  it('shows no power and toughness for a card without them', () => {
    render(<DecisionCard card={SPELL_SNARE} selected={false} onSelect={vi.fn()} />);
    expect(screen.getByRole('button', { name: /Spell Snare/ })).not.toHaveTextContent('/');
  });
});
