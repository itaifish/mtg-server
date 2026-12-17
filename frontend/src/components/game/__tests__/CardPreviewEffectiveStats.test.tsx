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
      name: 'Territorial Kavu',
      typeLine: 'Creature — Kavu',
      oracleText: 'Domain — Territorial Kavu\'s power and toughness are each equal to the number of basic land types among lands you control.',
      power: '1',
      toughness: '1',
    },
    loading: false,
  }),
}));

const KAVU = {
  objectId: 5,
  name: 'Territorial Kavu',
  oracleId: 'kavu-oracle',
  cardTypes: ['Creature'],
  manaCost: ['{1}', '{R}'],
  manaValue: 2,
  effectivePower: 5,
  effectiveToughness: 5,
};

const gameState: GetGameStateResponse = {
  gameId: 'g1',
  status: GameStatus.IN_PROGRESS,
  players: [
    { playerId: 'p1', name: 'Alice', lifeTotal: 20, ready: true, handSize: 1, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 },
  ],
  turnNumber: 1,
  actionCount: 0,
  hand: [KAVU],
};

describe('CardZoom effective power and toughness', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useGameStore.setState({ gameState });
    useUiStore.setState({ hoveredObjectId: KAVU.objectId });
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it('prefers the server values over the printed values from the oracle', () => {
    render(<CardHoverPreview />);

    act(() => {
      vi.advanceTimersByTime(250);
    });

    expect(screen.getByText('5/5')).toBeInTheDocument();
    expect(screen.queryByText('1/1')).not.toBeInTheDocument();
  });

  it('falls back to the printed values when the server sends none', () => {
    useGameStore.setState({
      gameState: {
        ...gameState,
        hand: [{ ...KAVU, effectivePower: undefined, effectiveToughness: undefined }],
      },
    });
    render(<CardHoverPreview />);

    act(() => {
      vi.advanceTimersByTime(250);
    });

    expect(screen.getByText('1/1')).toBeInTheDocument();
  });
});
