import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { CastingOverlay } from '../CastingOverlay';
import { useGameStore } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameStatus } from '@/types/enums';
import type { CardInfo, GetGameStateResponse, PermanentInfo } from '@/types/api';
import type { ManaPoolInfo } from '@/types/models';
import type { CardOracle } from '../useCardOracle';

const mockCastSpell = vi.fn();

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({
    activateManaAbility: vi.fn(),
    castSpell: mockCastSpell,
    isLoading: false,
    error: null,
  }),
}));

const CHORD: CardInfo = {
  objectId: 1,
  name: 'Chord of Calling',
  oracleId: 'chord',
  cardTypes: ['Instant'],
  manaCost: ['{X}', '{G}', '{G}', '{G}'],
  manaValue: 3,
};

const CHORD_ORACLE: CardOracle = {
  name: CHORD.name,
  typeLine: 'Instant',
  oracleText: 'Convoke (Your creatures can help cast this spell.)\nSearch your library for a creature card.',
};

vi.mock('../useCardOracle', () => ({
  useCardOracle: (cardName?: string) => ({
    data: cardName === CHORD.name ? CHORD_ORACLE : null,
    loading: false,
  }),
}));

const TAPPED_FORESTS: ManaPoolInfo = {
  white: { unrestricted: 0 },
  blue: { unrestricted: 0 },
  black: { unrestricted: 0 },
  red: { unrestricted: 0 },
  green: { unrestricted: 3 },
  colorless: { unrestricted: 0 },
};

function permanent(objectId: number, cardTypes: string[]): PermanentInfo {
  return {
    objectId,
    name: `Permanent ${objectId}`,
    controller: 'p1',
    owner: 'p1',
    cardTypes,
    subtypes: [],
    tapped: false,
    summoningSick: false,
    damageMarked: 0,
    counters: [],
    keywords: [],
  };
}

describe('CastingOverlay convoke', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ playerId: 'p1', gameId: 'g1' });
    const state: GetGameStateResponse = {
      gameId: 'g1',
      status: GameStatus.IN_PROGRESS,
      players: [{
        playerId: 'p1',
        name: 'Alice',
        lifeTotal: 20,
        ready: true,
        handSize: 1,
        librarySize: 50,
        poisonCounters: 0,
        mulliganCount: 0,
        hasKept: true,
        energy: 0,
        manaPool: TAPPED_FORESTS,
      }],
      turnNumber: 1,
      actionCount: 0,
      priorityPlayerId: 'p1',
      activePlayerId: 'p1',
      hand: [CHORD],
      battlefield: [
        permanent(10, ['Land']),
        permanent(11, ['Land']),
        permanent(12, ['Land']),
        permanent(20, ['Creature']),
        permanent(21, ['Creature']),
        permanent(22, ['Creature']),
        permanent(23, ['Creature']),
      ],
    };
    useGameStore.setState({ gameState: state, legalActions: [] });
    useUiStore.setState({
      pendingCast: {
        objectId: CHORD.objectId,
        cardName: CHORD.name,
        manaValue: CHORD.manaValue,
        manaCost: CHORD.manaCost,
      },
    });
  });

  it('counts creatures toward X and sends the cast for the server to convoke', async () => {
    render(<CastingOverlay />);

    for (let step = 0; step < 4; step++) {
      fireEvent.click(screen.getByLabelText('Increase X'));
    }
    expect(screen.getByLabelText('X value').textContent).toBe('4');
    expect(screen.getByLabelText('Increase X')).toBeDisabled();

    fireEvent.click(screen.getByText('Continue'));
    const cast = screen.getByText('Cast');
    expect(cast).not.toBeDisabled();
    fireEvent.click(cast);

    await waitFor(() => expect(mockCastSpell).toHaveBeenCalled());
    expect(mockCastSpell).toHaveBeenCalledWith(CHORD.objectId, [], undefined, 4);
  });
});
