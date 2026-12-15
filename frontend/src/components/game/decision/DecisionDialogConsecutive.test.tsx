import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { DecisionDialog } from './DecisionDialog';
import { useGameStore } from '@/stores/gameStore';
import { GameStatus } from '@/types/enums';
import type { CardInfo, PendingDecisionInfo } from '@/types/api';

const mockAnswerDecision = vi.fn();

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({ answerDecision: mockAnswerDecision }),
}));

vi.mock('@/hooks/useCardImage', () => ({
  useCardImage: () => null,
}));

vi.mock('@/components/game/useCardOracle', () => ({
  useCardOracle: () => ({ data: null, loading: false }),
}));

const DECIDER = 'p1';
const FIRST_ACTION_COUNT = 7;
const DAMAGE = 2;

function creature(objectId: number, name: string): CardInfo {
  return { objectId, name, oracleId: `oracle-${objectId}`, cardTypes: ['Creature'], manaCost: ['{G}'], manaValue: 1 };
}

const bears = creature(1, 'Grizzly Bears');
const elves = creature(2, 'Llanowar Elves');

function divideDamage(): PendingDecisionInfo {
  return {
    playerId: DECIDER,
    prompt: `Divide ${DAMAGE} combat damage`,
    decision: {
      chooseObjects: {
        min: DAMAGE,
        max: DAMAGE,
        legalTargets: [{ object: { objectId: bears.objectId } }, { object: { objectId: elves.objectId } }],
        cards: [bears, elves],
        revealHidden: false,
        allowRepeats: true,
      },
    },
  };
}

function setActionCount(actionCount: number) {
  useGameStore.setState({
    gameState: { gameId: 'game-1', status: GameStatus.IN_PROGRESS, players: [], turnNumber: 1, actionCount },
  });
}

describe('DecisionDialog with consecutive decisions', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    setActionCount(FIRST_ACTION_COUNT);
  });

  it('starts the second chooseObjects decision with no picks', async () => {
    const user = userEvent.setup();
    const { rerender } = render(<DecisionDialog pending={divideDamage()} playerId={DECIDER} />);
    await user.click(screen.getByRole('button', { name: /^Grizzly Bears/ }));
    await user.click(screen.getByRole('button', { name: /^Grizzly Bears/ }));
    expect(screen.getByText(`Choose ${DAMAGE}. Selected ${DAMAGE}.`)).toBeInTheDocument();

    setActionCount(FIRST_ACTION_COUNT + 1);
    rerender(<DecisionDialog pending={divideDamage()} playerId={DECIDER} />);

    expect(screen.getByText(`Choose ${DAMAGE}. Selected 0.`)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /confirm/i })).toBeDisabled();
  });

  it('keeps the picks while the same decision is polled again', async () => {
    const user = userEvent.setup();
    const { rerender } = render(<DecisionDialog pending={divideDamage()} playerId={DECIDER} />);
    await user.click(screen.getByRole('button', { name: /^Llanowar Elves/ }));

    rerender(<DecisionDialog pending={divideDamage()} playerId={DECIDER} />);

    expect(screen.getByText(`Choose ${DAMAGE}. Selected 1.`)).toBeInTheDocument();
  });
});
