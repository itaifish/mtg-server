import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { DecisionDialog } from './DecisionDialog';
import { useGameStore } from '@/stores/gameStore';
import { GameStatus } from '@/types/enums';
import type { CardInfo, GetGameStateResponse, PendingDecisionInfo } from '@/types/api';
import { axe } from '@/test/axe';

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({ answerDecision: vi.fn(), error: 'The server refused that answer.' }),
}));
vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => undefined }));
vi.mock('../useCardOracle', () => ({ useCardOracle: () => ({ data: undefined, loading: false }) }));

const ME = 'p1';
const BOLT: CardInfo = { objectId: 1, name: 'Lightning Bolt', oracleId: 'oracle-bolt', cardTypes: ['Instant'], manaCost: ['{R}'], manaValue: 1 };
const BEARS: CardInfo = { objectId: 2, name: 'Grizzly Bears', oracleId: 'oracle-bears', cardTypes: ['Creature'], manaCost: ['{1}', '{G}'], manaValue: 2 };
const HIDDEN_CARD_ID = 3;

type Decision = PendingDecisionInfo['decision'];

const DECISIONS: Record<string, Decision> = {
  'a yes or no question': { yesNo: {} },
  'a choice of cards and players': {
    chooseObjects: {
      min: 1, max: 2, revealHidden: false, allowRepeats: false, cards: [BOLT, BEARS],
      legalTargets: [{ object: { objectId: BOLT.objectId } }, { object: { objectId: HIDDEN_CARD_ID } }, { player: { playerId: 'p2' } }],
    },
  },
  'a division of damage': {
    chooseObjects: {
      min: 3, max: 3, revealHidden: false, allowRepeats: true, cards: [BEARS],
      legalTargets: [{ object: { objectId: BEARS.objectId } }, { player: { playerId: 'p2' } }],
    },
  },
  'a number': { chooseNumber: { min: 0, max: 5 } },
  'a choice of modes': { chooseMode: { min: 1, max: 1, options: [{ label: 'Draw a card' }, { label: 'Gain 3 life' }] } },
  'an order': { orderObjects: { objectIds: [BOLT.objectId, BEARS.objectId], cards: [BOLT, BEARS] } },
};

describe('DecisionDialog accessibility', () => {
  beforeEach(() => {
    useGameStore.setState({
      gameState: {
        gameId: 'g1', status: GameStatus.IN_PROGRESS, turnNumber: 1, actionCount: 0,
        players: [{ playerId: ME, name: 'Alice' }, { playerId: 'p2', name: 'Bob' }],
      } as GetGameStateResponse,
    });
  });

  it.each(Object.entries(DECISIONS))('has no serious or critical violations for %s', async (_name, decision) => {
    const { baseElement } = render(
      <DecisionDialog pending={{ playerId: ME, prompt: 'Choose what happens.', decision }} playerId={ME} />,
    );
    const firstOption = screen.getAllByRole('button')[0];
    await userEvent.click(firstOption);
    expect(screen.getByRole('alert')).toHaveTextContent('The server refused that answer.');
    expect(await axe(baseElement)).toHaveNoViolations();
  });
});
