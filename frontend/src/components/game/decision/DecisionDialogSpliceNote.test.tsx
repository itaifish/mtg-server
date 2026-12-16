import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, within } from '@testing-library/react';
import { DecisionDialog } from './DecisionDialog';
import { SPLICE_POOL_NOTE, SPLICE_PROMPT } from './decisionNotes';
import { useGameStore } from '@/stores/gameStore';
import type { CardInfo, PendingDecisionInfo } from '@/types/api';
import { IN_GAME, ME } from '../__tests__/gameA11yFixtures';

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({ answerDecision: vi.fn() }),
}));
vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => null }));
vi.mock('@/components/game/useCardOracle', () => ({ useCardOracle: () => ({ data: undefined, loading: false }) }));

const RITUAL = 7;
const DESPERATE_RITUAL: CardInfo = {
  objectId: RITUAL,
  name: 'Desperate Ritual',
  oracleId: 'oracle-desperate-ritual',
  cardTypes: ['Instant'],
  manaCost: ['{1}', '{R}'],
  manaValue: 2,
};

function chooseCards(prompt: string): PendingDecisionInfo {
  return {
    playerId: ME,
    prompt,
    decision: {
      chooseObjects: {
        min: 0,
        max: 1,
        legalTargets: [{ object: { objectId: RITUAL } }],
        cards: [DESPERATE_RITUAL],
        revealHidden: true,
        allowRepeats: false,
      },
    },
  };
}

describe('DecisionDialog splice note', () => {
  beforeEach(() => {
    useGameStore.setState({ gameState: IN_GAME });
  });

  it('says the splice is offered because of the mana in the pool', () => {
    render(<DecisionDialog pending={chooseCards(SPLICE_PROMPT)} playerId={ME} />);

    expect(within(screen.getByRole('dialog', { name: 'Game decision' })).getByText(SPLICE_POOL_NOTE)).toBeInTheDocument();
  });

  it('shows no note for another choice of cards', () => {
    render(<DecisionDialog pending={chooseCards('Choose the cards to discard for the cost')} playerId={ME} />);

    expect(screen.queryByText(SPLICE_POOL_NOTE)).not.toBeInTheDocument();
  });
});
