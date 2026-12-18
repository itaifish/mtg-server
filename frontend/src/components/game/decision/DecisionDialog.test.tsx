import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { DecisionDialog } from './DecisionDialog';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameStatus } from '@/types/enums';
import type { CardInfo, PendingDecisionInfo } from '@/types/api';
import type { PlayerInfo } from '@/types/models';

const mockAnswerDecision = vi.fn();

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({ answerDecision: mockAnswerDecision }),
}));

vi.mock('@/hooks/useCardImage', () => ({
  useCardImage: () => null,
}));

vi.mock('@/components/game/useCardOracle', () => ({
  useCardOracle: () => ({
    data: { name: 'Lightning Bolt', typeLine: 'Instant', oracleText: 'Lightning Bolt deals 3 damage to any target.' },
    loading: false,
  }),
}));

const players: PlayerInfo[] = [
  { playerId: 'p1', name: 'Alice', lifeTotal: 20, ready: true, handSize: 0, librarySize: 40, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 },
  { playerId: 'p2', name: 'Bob', lifeTotal: 20, ready: true, handSize: 0, librarySize: 40, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 },
];

const bolt: CardInfo = {
  objectId: 1,
  name: 'Lightning Bolt',
  oracleId: 'oracle-bolt',
  cardTypes: ['Instant'],
  manaCost: ['{R}'],
  manaValue: 1,
};

const bears: CardInfo = {
  objectId: 2,
  name: 'Grizzly Bears',
  oracleId: 'oracle-bears',
  cardTypes: ['Creature'],
  manaCost: ['{1}', '{G}'],
  manaValue: 2,
};

function pending(decision: PendingDecisionInfo['decision'], playerId = 'p1'): PendingDecisionInfo {
  return { playerId, prompt: 'Choose what happens.', decision };
}

function renderDecision(decision: PendingDecisionInfo['decision'], playerId = 'p1') {
  return render(<DecisionDialog pending={pending(decision, playerId)} playerId="p1" />);
}

describe('DecisionDialog', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useGameStore.setState({
      gameState: {
        gameId: 'game-1',
        status: GameStatus.IN_PROGRESS,
        players,
        turnNumber: 1,
        actionCount: 0,
      },
    });
  });

  it('renders the decision from the game store when given no props', () => {
    useGameStore.setState((state) => ({
      gameState: state.gameState
        ? { ...state.gameState, pendingDecision: pending({ yesNo: {} }) }
        : null,
    }));
    useLobbyStore.setState({ playerId: 'p1' });

    render(<DecisionDialog />);

    expect(screen.getByText('Choose what happens.')).toBeInTheDocument();
  });

  it('renders nothing when another player must decide', () => {
    const { container } = renderDecision({ yesNo: {} }, 'p2');

    expect(container.innerHTML).toBe('');
  });

  it('answers yes and no', async () => {
    const user = userEvent.setup();
    renderDecision({ yesNo: {} });

    await user.click(screen.getByRole('button', { name: 'Yes' }));
    expect(mockAnswerDecision).toHaveBeenCalledWith({ yesNo: { value: true } });

    await user.click(screen.getByRole('button', { name: 'No' }));
    expect(mockAnswerDecision).toHaveBeenCalledWith({ yesNo: { value: false } });
  });

  it('chooses cards and players up to the maximum', async () => {
    const user = userEvent.setup();
    renderDecision({
      chooseObjects: {
        min: 1,
        max: 2,
        legalTargets: [{ object: { objectId: 1 } }, { player: { playerId: 'p2' } }],
        cards: [bolt],
        revealHidden: false,
        allowRepeats: false,
      },
    });

    const confirm = screen.getByRole('button', { name: /confirm/i });
    expect(confirm).toBeDisabled();

    await user.click(screen.getByRole('button', { name: /Lightning Bolt/ }));
    expect(confirm).toBeEnabled();
    await user.click(screen.getByRole('button', { name: 'Bob (opponent)' }));
    expect(screen.getByRole('button', { name: 'Bob (opponent)' })).toHaveAttribute('aria-pressed', 'true');
    await user.click(confirm);

    expect(mockAnswerDecision).toHaveBeenCalledWith({
      chooseObjects: {
        targets: [{ object: { objectId: 1 } }, { player: { playerId: 'p2' } }],
      },
    });
  });

  it('does not let a choice exceed the maximum', async () => {
    const user = userEvent.setup();
    renderDecision({
      chooseObjects: {
        min: 1,
        max: 2,
        legalTargets: [{ object: { objectId: 1 } }, { player: { playerId: 'p1' } }, { player: { playerId: 'p2' } }],
        cards: [bolt],
        revealHidden: false,
        allowRepeats: false,
      },
    });

    await user.click(screen.getByRole('button', { name: /Lightning Bolt/ }));
    await user.click(screen.getByRole('button', { name: 'Alice (you)' }));
    const bob = screen.getByRole('button', { name: 'Bob (opponent)' });
    expect(bob).toBeDisabled();
    await user.click(screen.getByRole('button', { name: /confirm/i }));

    expect(mockAnswerDecision).toHaveBeenCalledWith({
      chooseObjects: { targets: [{ object: { objectId: 1 } }, { player: { playerId: 'p1' } }] },
    });
  });

  it('chooses a number with the stepper', async () => {
    const user = userEvent.setup();
    renderDecision({ chooseNumber: { min: 0, max: 5 } });

    await user.click(screen.getByRole('button', { name: 'Increase' }));
    await user.click(screen.getByRole('button', { name: 'Increase' }));
    await user.click(screen.getByRole('button', { name: /confirm/i }));

    expect(mockAnswerDecision).toHaveBeenCalledWith({ chooseNumber: { value: 2 } });
  });

  it('chooses a mode from the labelled list', async () => {
    const user = userEvent.setup();
    renderDecision({
      chooseMode: {
        min: 1,
        max: 1,
        options: [{ label: 'Draw a card' }, { label: 'Gain 3 life' }],
      },
    });

    await user.click(screen.getByRole('button', { name: 'Draw a card' }));
    await user.click(screen.getByRole('button', { name: /confirm/i }));

    expect(mockAnswerDecision).toHaveBeenCalledWith({ chooseMode: { indices: [0] } });
  });

  it('reorders objects and sends the order', async () => {
    const user = userEvent.setup();
    renderDecision({
      orderObjects: { objectIds: [1, 2], cards: [bolt, bears] },
    });

    await user.click(screen.getByRole('button', { name: 'Move Lightning Bolt down' }));
    await user.click(screen.getByRole('button', { name: /confirm order/i }));

    expect(mockAnswerDecision).toHaveBeenCalledWith({ orderObjects: { objectIds: [2, 1] } });
  });

  it('does not block the board with a modal overlay', () => {
    renderDecision({ chooseNumber: { min: 0, max: 1 } });

    expect(screen.getByRole('dialog')).toHaveAttribute('aria-modal', 'false');
    fireEvent.keyDown(document.body, { key: 'Escape' });
    expect(screen.getByRole('dialog')).toBeInTheDocument();
  });
});
