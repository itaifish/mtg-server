import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/react';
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
const DEFENDER = 'p2';
const DAMAGE = 10;
const TO_BLOCKER = 3;
const TO_PLAYER = DAMAGE - TO_BLOCKER;

const bears: CardInfo = {
  objectId: 1, name: 'Grizzly Bears', oracleId: 'oracle-1', cardTypes: ['Creature'], manaCost: ['{G}'], manaValue: 1,
};

function renderDivision(allowRepeats: boolean) {
  const pending: PendingDecisionInfo = {
    playerId: DECIDER,
    prompt: `Divide ${DAMAGE} combat damage`,
    decision: {
      chooseObjects: {
        min: allowRepeats ? DAMAGE : 1,
        max: allowRepeats ? DAMAGE : 1,
        legalTargets: [{ object: { objectId: bears.objectId } }, { player: { playerId: DEFENDER } }],
        cards: [bears],
        revealHidden: false,
        allowRepeats,
      },
    },
  };
  render(<DecisionDialog pending={pending} playerId={DECIDER} />);
}

describe('DecisionDialog damage amounts', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useGameStore.setState({
      gameState: { gameId: 'game-1', status: GameStatus.IN_PROGRESS, players: [], turnNumber: 1, actionCount: 0 },
    });
  });

  it('divides damage with one amount per recipient and sends one target per point', async () => {
    const user = userEvent.setup();
    renderDivision(true);

    fireEvent.change(screen.getByRole('spinbutton', { name: 'Amount for Grizzly Bears' }), { target: { value: String(TO_BLOCKER) } });
    fireEvent.change(screen.getByRole('spinbutton', { name: `Amount for ${DEFENDER}` }), { target: { value: String(TO_PLAYER) } });
    expect(screen.getByText(`Choose ${DAMAGE}. Selected ${DAMAGE}.`)).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: /confirm/i }));

    expect(mockAnswerDecision).toHaveBeenCalledWith({
      chooseObjects: {
        targets: [
          ...Array.from({ length: TO_BLOCKER }, () => ({ object: { objectId: bears.objectId } })),
          ...Array.from({ length: TO_PLAYER }, () => ({ player: { playerId: DEFENDER } })),
        ],
      },
    });
  });

  it('caps an amount at the damage still left to assign', () => {
    renderDivision(true);

    fireEvent.change(screen.getByRole('spinbutton', { name: 'Amount for Grizzly Bears' }), { target: { value: String(TO_BLOCKER) } });
    fireEvent.change(screen.getByRole('spinbutton', { name: `Amount for ${DEFENDER}` }), { target: { value: String(DAMAGE) } });

    expect(screen.getByRole('spinbutton', { name: `Amount for ${DEFENDER}` })).toHaveValue(TO_PLAYER);
  });

  it('shows no amount inputs when a target can be chosen only once', () => {
    renderDivision(false);
    expect(screen.queryByRole('spinbutton')).not.toBeInTheDocument();
  });
});
