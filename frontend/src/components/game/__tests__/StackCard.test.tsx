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
    { playerId: 'p2', name: 'Bob', lifeTotal: 20, ready: true, handSize: 7, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 },
  ],
  turnNumber: 1,
  actionCount: 0,
  battlefield: [
    {
      objectId: 42,
      name: 'Grizzly Bears',
      oracleId: 'bear-oracle',
      controller: 'p2',
      owner: 'p2',
      cardTypes: ['Creature'],
      subtypes: ['Bear'],
      tapped: false,
      summoningSick: false,
      damageMarked: 0,
      counters: [],
      keywords: [],
    },
  ],
};

describe('StackCard', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    useGameStore.setState({ gameState });
  });

  it('names the spell, its source, its controller and its targets', () => {
    render(
      <StackCard
        entry={{
          name: 'Lightning Bolt',
          controller: 'p1',
          objectId: 7,
          targets: [{ object: { objectId: 42 } }],
        }}
        index={0}
        total={1}
      />,
    );

    expect(screen.getByText('Lightning Bolt')).toBeInTheDocument();
    expect(screen.getByText('Spell · Alice')).toBeInTheDocument();
    expect(screen.getByText('Targets: Grizzly Bears')).toBeInTheDocument();
  });

  it('shows ability text for an activated ability', () => {
    render(
      <StackCard
        entry={{
          name: 'Llanowar Elves',
          controller: 'p2',
          abilityText: '{T}: Add {G}.',
          targets: [{ player: { playerId: 'p2' } }],
        }}
        index={0}
        total={1}
      />,
    );

    expect(screen.getByText('Ability · Bob')).toBeInTheDocument();
    expect(screen.getByText('{T}: Add {G}.')).toBeInTheDocument();
    expect(screen.getByText('Targets: Bob')).toBeInTheDocument();
  });
});