import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import { StackCard } from '../StackCard';
import { useGameStore } from '@/stores/gameStore';
import { GameStatus } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';

vi.mock('@/hooks/useCardImage', () => ({
  useCardImage: () => null,
}));

const gameState: GetGameStateResponse = {
  gameId: 'g1',
  status: GameStatus.IN_PROGRESS,
  players: [
    { playerId: 'p1', name: 'Alice', lifeTotal: 20, ready: true, handSize: 7, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 },
  ],
  turnNumber: 1,
  actionCount: 0,
};

describe('StackCard ability text', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    useGameStore.setState({ gameState });
  });

  it('spells out internal effect names and leaves out placeholders', () => {
    render(
      <StackCard
        entry={{
          name: 'Misty Rainforest',
          controller: 'p1',
          abilityText: '{T}, Pay 1 life, Sacrifice this permanent: SearchLibrary',
        }}
        index={0}
        total={1}
      />,
    );
    expect(screen.getByText('{T}, Pay 1 life, Sacrifice this permanent: Search library')).toBeInTheDocument();

    render(
      <StackCard
        entry={{
          name: 'Yawgmoth, Thran Physician',
          controller: 'p1',
          abilityText: 'Pay 1 life, Sacrifice another creature: Sequence',
        }}
        index={1}
        total={2}
      />,
    );
    expect(screen.getByText('Pay 1 life, Sacrifice another creature')).toBeInTheDocument();
    expect(screen.queryByText(/Sequence/)).not.toBeInTheDocument();
  });
});
