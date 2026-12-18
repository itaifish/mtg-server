import { describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import type { CardInfo, ChooseObjectsDecision, GetGameStateResponse } from '@/types/api';
import { ChooseObjectsView } from './ChooseObjectsView';

vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => undefined }));
vi.mock('../useCardOracle', () => ({ useCardOracle: () => ({ data: undefined, loading: false }) }));

const BOB = 'bob';
const UNTAPPED = 11;
const TAPPED = 12;

const bearsCard = (objectId: number): CardInfo => ({
  objectId,
  name: 'Grizzly Bears',
  oracleId: 'oracle-bears',
  cardTypes: ['Creature'],
  manaCost: ['{1}', '{G}'],
  manaValue: 2,
});

const SACRIFICE: ChooseObjectsDecision = {
  min: 1,
  max: 1,
  revealHidden: false,
  allowRepeats: false,
  legalTargets: [{ object: { objectId: UNTAPPED } }, { object: { objectId: TAPPED } }],
  cards: [bearsCard(UNTAPPED), bearsCard(TAPPED)],
};

const STATE = {
  players: [{ playerId: BOB, name: 'Bob' }],
  battlefield: [
    { objectId: UNTAPPED, name: 'Grizzly Bears', controller: BOB, tapped: false, damageMarked: 0, counters: [] },
    { objectId: TAPPED, name: 'Grizzly Bears', controller: BOB, tapped: true, damageMarked: 0, counters: [] },
  ],
} as unknown as GetGameStateResponse;

describe('a choice between two permanents with the same name', () => {
  it('shows each one as a separate card with its tapped state', () => {
    render(<ChooseObjectsView decision={SACRIFICE} players={[]} gameState={STATE} viewerId={BOB} submitting={false} onAnswer={vi.fn()} />);

    expect(screen.getAllByRole('button', { pressed: false })).toHaveLength(SACRIFICE.cards.length);
    expect(screen.getByText('(untapped)')).toBeInTheDocument();
    expect(screen.getByText('(tapped)')).toBeInTheDocument();
  });

  it('answers with the object the player picked', async () => {
    const onAnswer = vi.fn();
    render(<ChooseObjectsView decision={SACRIFICE} players={[]} gameState={STATE} viewerId={BOB} submitting={false} onAnswer={onAnswer} />);

    const [, tappedCard] = screen.getAllByRole('button', { pressed: false });
    await userEvent.click(tappedCard);
    await userEvent.click(screen.getByRole('button', { name: /Confirm/ }));

    expect(onAnswer).toHaveBeenCalledWith([{ object: { objectId: TAPPED } }]);
  });
});
