import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, render, screen } from '@testing-library/react';
import { CardHoverPreview } from '../CardPreview';
import { useGameStore } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';
import { GameStatus } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';

vi.mock('@/hooks/useCardImage', () => ({
  useCardImage: () => 'blob:card-image',
}));

vi.mock('../useCardOracle', () => ({
  useCardOracle: () => ({
    data: {
      name: 'Lightning Bolt',
      typeLine: 'Instant',
      oracleText: 'Lightning Bolt deals 3 damage to any target.',
    },
    loading: false,
  }),
}));

const gameState: GetGameStateResponse = {
  gameId: 'g1',
  status: GameStatus.IN_PROGRESS,
  players: [
    { playerId: 'p1', name: 'Alice', lifeTotal: 20, ready: true, handSize: 1, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 },
  ],
  turnNumber: 1,
  actionCount: 0,
  hand: [{
    objectId: 5,
    name: 'Lightning Bolt',
    oracleId: 'bolt-oracle',
    cardTypes: ['Instant'],
    manaCost: ['{R}'],
    manaValue: 1,
  }],
};

describe('CardHoverPreview', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useGameStore.setState({ gameState });
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it('shows the large Scryfall image and oracle text after hover settles', () => {
    useUiStore.setState({ hoveredObjectId: 5 });
    render(<CardHoverPreview />);

    expect(screen.queryByText('Lightning Bolt deals 3 damage to any target.')).not.toBeInTheDocument();

    act(() => {
      vi.advanceTimersByTime(250);
    });

    expect(screen.getByText('Lightning Bolt deals 3 damage to any target.')).toBeInTheDocument();
    expect(screen.getByAltText('Lightning Bolt')).toHaveAttribute('src', 'blob:card-image');
    expect(screen.getByRole('img', { name: '{R}' })).toBeInTheDocument();
  });
});