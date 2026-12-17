import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { PregamePanel } from '../PregamePanel';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameStatus } from '@/types/enums';
import type { CardInfo } from '@/types/api';

const mockKeepHand = vi.fn();
const mockMulligan = vi.fn();

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({
    chooseFirstPlayer: vi.fn(),
    keepHand: mockKeepHand,
    mulligan: mockMulligan,
    isLoading: false,
  }),
}));

vi.mock('@/hooks/useCardImage', () => ({
  useCardImage: () => null,
}));

vi.mock('@/components/game/useCardOracle', () => ({
  useCardOracle: () => ({ data: null, loading: false }),
}));

const hand: CardInfo[] = [
  { objectId: 1, name: 'Mountain', oracleId: 'o1', cardTypes: ['Land'], manaValue: 0 },
  { objectId: 2, name: 'Lightning Bolt', oracleId: 'o2', cardTypes: ['Instant'], manaCost: ['{R}'], manaValue: 1 },
  { objectId: 3, name: 'Grizzly Bears', oracleId: 'o3', cardTypes: ['Creature'], manaCost: ['{1}', '{G}'], manaValue: 2 },
  { objectId: 4, name: 'Forest', oracleId: 'o4', cardTypes: ['Land'], manaValue: 0 },
  { objectId: 5, name: 'Island', oracleId: 'o5', cardTypes: ['Land'], manaValue: 0 },
  { objectId: 6, name: 'Swamp', oracleId: 'o6', cardTypes: ['Land'], manaValue: 0 },
  { objectId: 7, name: 'Plains', oracleId: 'o7', cardTypes: ['Land'], manaValue: 0 },
];

describe('mulligan hand', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useLobbyStore.setState({ gameId: 'game-1', playerId: 'p1' });
    useGameStore.setState({
      gameState: {
        gameId: 'game-1',
        status: GameStatus.MULLIGAN,
        players: [
          { playerId: 'p1', name: 'Alice', lifeTotal: 20, ready: true, handSize: 7, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: false, energy: 0 },
        ],
        turnNumber: 0,
        actionCount: 0,
        hand,
      },
    });
  });

  it('shows all seven cards', () => {
    render(<PregamePanel />);

    for (const card of hand) {
      const name = card.manaCost ? `${card.name} Mana cost: ${card.manaCost.join(' ')}` : card.name;
      expect(screen.getByRole('button', { name })).toBeInTheDocument();
    }
  });

  it('lets the player bottom cards after a mulligan', async () => {
    const user = userEvent.setup();
    useGameStore.setState((state) => ({
      gameState: state.gameState
        ? {
            ...state.gameState,
            players: state.gameState.players.map((player) => ({ ...player, mulliganCount: 2 })),
          }
        : null,
    }));
    render(<PregamePanel />);

    const keep = screen.getByRole('button', { name: /keep/i });
    expect(keep).toBeDisabled();

    await user.click(screen.getByRole('button', { name: 'Mountain' }));
    await user.click(screen.getByRole('button', { name: /^Lightning Bolt Mana cost: \{R\}/ }));
    expect(keep).toBeEnabled();
    await user.click(keep);

    expect(mockKeepHand).toHaveBeenCalledWith([1, 2]);
  });
});
