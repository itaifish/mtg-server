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
const DAMAGE = 3;
const DISCARD_COUNT = 2;

function creature(objectId: number, name: string): CardInfo {
  return { objectId, name, oracleId: `oracle-${objectId}`, cardTypes: ['Creature'], manaCost: ['{G}'], manaValue: 1 };
}

const bears = creature(1, 'Grizzly Bears');
const elves = creature(2, 'Llanowar Elves');
const wolf = creature(3, 'Timberland Wolf');

function renderDecision(prompt: string, decision: PendingDecisionInfo['decision']) {
  render(<DecisionDialog pending={{ playerId: DECIDER, prompt, decision }} playerId={DECIDER} />);
}

describe('DecisionDialog repeated and hand-size choices', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useGameStore.setState({
      gameState: { gameId: 'game-1', status: GameStatus.IN_PROGRESS, players: [], turnNumber: 1, actionCount: 0 },
    });
  });

  it('divides combat damage one point per pick and lets a pick be taken back', async () => {
    const user = userEvent.setup();
    renderDecision('Divide 3 combat damage', {
      chooseObjects: {
        min: DAMAGE,
        max: DAMAGE,
        legalTargets: [{ object: { objectId: bears.objectId } }, { object: { objectId: elves.objectId } }],
        cards: [bears, elves],
        revealHidden: false,
        allowRepeats: true,
      },
    });

    const confirm = screen.getByRole('button', { name: /confirm/i });
    await user.click(screen.getByRole('button', { name: /^Grizzly Bears/ }));
    await user.click(screen.getByRole('button', { name: /^Grizzly Bears/ }));
    expect(screen.getByText('x2')).toBeInTheDocument();
    expect(confirm).toBeDisabled();

    await user.click(screen.getByRole('button', { name: /^Llanowar Elves/ }));
    await user.click(screen.getByRole('button', { name: /^Llanowar Elves/ }));
    expect(screen.getByText(`Choose ${DAMAGE}. Selected ${DAMAGE}.`)).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Remove one Llanowar Elves' }));
    await user.click(screen.getByRole('button', { name: /^Grizzly Bears/ }));
    await user.click(confirm);

    expect(mockAnswerDecision).toHaveBeenCalledWith({
      chooseObjects: { targets: Array.from({ length: DAMAGE }, () => ({ object: { objectId: bears.objectId } })) },
    });
  });

  it('discards exactly the excess cards from a revealed hand', async () => {
    const user = userEvent.setup();
    renderDecision('Discard 2 card(s) down to your maximum hand size', {
      chooseObjects: {
        min: DISCARD_COUNT,
        max: DISCARD_COUNT,
        legalTargets: [bears, elves, wolf].map((card) => ({ object: { objectId: card.objectId } })),
        cards: [bears, elves, wolf],
        revealHidden: true,
        allowRepeats: false,
      },
    });

    expect(screen.getByText('Discard 2 card(s) down to your maximum hand size')).toBeInTheDocument();
    const confirm = screen.getByRole('button', { name: /confirm/i });
    await user.click(screen.getByRole('button', { name: /^Grizzly Bears/ }));
    expect(confirm).toBeDisabled();
    await user.click(screen.getByRole('button', { name: /^Timberland Wolf/ }));
    expect(screen.getByRole('button', { name: /^Llanowar Elves/ })).toBeDisabled();
    await user.click(confirm);

    expect(mockAnswerDecision).toHaveBeenCalledWith({
      chooseObjects: { targets: [{ object: { objectId: bears.objectId } }, { object: { objectId: wolf.objectId } }] },
    });
  });
});
