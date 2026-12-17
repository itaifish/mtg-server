import { describe, expect, it, vi } from 'vitest';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import type { CardInfo, ChooseObjectsDecision } from '@/types/api';
import { axe } from '@/test/axe';
import { ChooseObjectsView, NOT_CHOOSABLE_LABEL, SEEN_CARDS_LABEL, seenOnlyCards } from './ChooseObjectsView';

vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => undefined }));
vi.mock('../useCardOracle', () => ({ useCardOracle: () => ({ data: undefined, loading: false }) }));

const WOLF: CardInfo = { objectId: 1, name: 'Young Wolf', oracleId: 'oracle-wolf', cardTypes: ['Creature'], manaCost: ['{G}'], manaValue: 1 };
const YAWGMOTH: CardInfo = { objectId: 2, name: 'Yawgmoth, Thran Physician', oracleId: 'oracle-yawgmoth', cardTypes: ['Creature'], manaCost: ['{2}', '{B}', '{B}'], manaValue: 4 };
const FOREST: CardInfo = { objectId: 3, name: 'Forest', oracleId: 'oracle-forest', cardTypes: ['Land'], manaValue: 0 };
const CHORD: CardInfo = { objectId: 4, name: 'Chord of Calling', oracleId: 'oracle-chord', cardTypes: ['Instant'], manaCost: ['{X}', '{G}', '{G}', '{G}'], manaValue: 3 };

const RITUAL: ChooseObjectsDecision = {
  min: 0,
  max: 1,
  revealHidden: true,
  allowRepeats: false,
  legalTargets: [{ object: { objectId: WOLF.objectId } }],
  cards: [WOLF, YAWGMOTH, FOREST, CHORD],
};

function renderRitual(onAnswer = vi.fn()) {
  return render(<ChooseObjectsView decision={RITUAL} players={[]} submitting={false} onAnswer={onAnswer} />);
}

describe('seenOnlyCards', () => {
  it('keeps the cards no legal target names, in server order', () => {
    expect(seenOnlyCards(RITUAL)).toEqual([YAWGMOTH, FOREST, CHORD]);
  });

  it('is empty when every card is a legal target', () => {
    expect(seenOnlyCards({ ...RITUAL, cards: [WOLF] })).toEqual([]);
  });

  it('ignores player targets', () => {
    expect(seenOnlyCards({ ...RITUAL, legalTargets: [{ player: { playerId: 'p1' } }], cards: [FOREST] })).toEqual([FOREST]);
  });
});

describe('the Birthing Ritual decision', () => {
  it('shows every looked-at card beside the creature to sacrifice', () => {
    renderRitual();

    const seen = screen.getByRole('region', { name: SEEN_CARDS_LABEL });
    const items = within(seen).getAllByRole('listitem');
    [YAWGMOTH, FOREST, CHORD].forEach((card, index) => {
      expect(within(items[index]).getByText(card.name)).toBeInTheDocument();
    });
    expect(items).toHaveLength(3);
  });

  it('marks each seen card as not choosable in words and gives it no button', () => {
    renderRitual();

    const seen = screen.getByRole('region', { name: SEEN_CARDS_LABEL });
    expect(within(seen).getAllByText(NOT_CHOOSABLE_LABEL)).toHaveLength(3);
    expect(within(seen).queryAllByRole('button')).toHaveLength(0);
  });

  it('shows the type and mana cost of a seen card', () => {
    renderRitual();

    const seen = screen.getByRole('region', { name: SEEN_CARDS_LABEL });
    expect(within(seen).getByText('Land')).toBeInTheDocument();
    expect(within(seen).getByRole('img', { name: 'Mana cost: {2} {B} {B}' })).toBeInTheDocument();
  });

  it('has no serious accessibility violations', async () => {
    const { baseElement } = renderRitual();

    expect(await axe(baseElement)).toHaveNoViolations();
  });

  it('sends the legal creature', async () => {
    const onAnswer = vi.fn();
    renderRitual(onAnswer);

    await userEvent.click(screen.getByRole('button', { name: /^Young Wolf/ }));
    await userEvent.click(screen.getByRole('button', { name: 'Confirm (1)' }));

    expect(onAnswer).toHaveBeenCalledWith([{ object: { objectId: WOLF.objectId } }]);
  });

  it('shows no seen section when every card is choosable', () => {
    render(
      <ChooseObjectsView decision={{ ...RITUAL, cards: [WOLF] }} players={[]} submitting={false} onAnswer={vi.fn()} />,
    );

    expect(screen.queryByRole('region', { name: SEEN_CARDS_LABEL })).not.toBeInTheDocument();
  });
});
