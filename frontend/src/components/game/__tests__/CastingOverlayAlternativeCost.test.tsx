import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { CastingOverlay } from '../CastingOverlay';
import { useGameStore } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { CastWay, GameStatus, LegalActionType } from '@/types/enums';
import type { CardInfo, GetGameStateResponse } from '@/types/api';
import type { LegalAction, ManaPoolInfo } from '@/types/models';
import { ALTERNATIVE_COST_LABELS } from '../alternativeCost';

const mockCastSpell = vi.fn();

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({
    activateManaAbility: vi.fn(),
    activateAbility: vi.fn(),
    castSpell: mockCastSpell,
    isLoading: false,
    error: null,
  }),
}));

vi.mock('../useCardOracle', () => ({ useCardOracle: () => ({ data: null, loading: false }) }));

const RIDER: CardInfo = {
  objectId: 21,
  name: 'Allosaurus Rider',
  oracleId: 'rider',
  cardTypes: ['Creature'],
  manaCost: ['{5}', '{G}', '{G}'],
  manaValue: 7,
};

const RIDDLER: CardInfo = {
  objectId: 22,
  name: 'Quantum Riddler',
  oracleId: 'riddler',
  cardTypes: ['Creature'],
  manaCost: ['{3}', '{U}', '{U}'],
  manaValue: 5,
};

const ONE_BLUE_ONE_GREEN: ManaPoolInfo = {
  white: { unrestricted: 0 },
  blue: { unrestricted: 1 },
  black: { unrestricted: 0 },
  red: { unrestricted: 0 },
  green: { unrestricted: 1 },
  colorless: { unrestricted: 0 },
};

const CASTS: LegalAction[] = [
  {
    actionType: LegalActionType.CAST_SPELL,
    objectId: RIDER.objectId,
    manaCost: RIDER.manaCost,
    alternativeCosts: [{ castWay: CastWay.PITCH, manaCost: [] }],
  },
  {
    actionType: LegalActionType.CAST_SPELL,
    objectId: RIDDLER.objectId,
    manaCost: RIDDLER.manaCost,
    alternativeCosts: [{ castWay: CastWay.WARP, manaCost: ['{1}', '{U}'] }],
  },
];

function start(card: CardInfo) {
  useUiStore.setState({
    pendingCast: { objectId: card.objectId, cardName: card.name, manaValue: card.manaValue, manaCost: card.manaCost },
  });
}

describe('CastingOverlay alternative costs', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ playerId: 'p1', gameId: 'g1' });
    const state: GetGameStateResponse = {
      gameId: 'g1',
      status: GameStatus.IN_PROGRESS,
      players: [{
        playerId: 'p1', name: 'Alice', lifeTotal: 20, ready: true, handSize: 2, librarySize: 50,
        poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0, manaPool: ONE_BLUE_ONE_GREEN,
      }],
      turnNumber: 3,
      actionCount: 0,
      priorityPlayerId: 'p1',
      activePlayerId: 'p1',
      hand: [RIDER, RIDDLER],
      battlefield: [],
    };
    useGameStore.setState({ gameState: state, legalActions: CASTS });
  });

  it('casts a card for a cost with no mana, such as exiling cards from the hand', async () => {
    start(RIDER);
    render(<CastingOverlay />);
    expect(screen.getByText('Cast')).toBeDisabled();

    fireEvent.click(screen.getByText(ALTERNATIVE_COST_LABELS.PITCH));
    fireEvent.click(screen.getByText('Cast'));

    await waitFor(() => expect(mockCastSpell).toHaveBeenCalled());
    expect(mockCastSpell).toHaveBeenCalledWith(RIDER.objectId, [], undefined, undefined, CastWay.PITCH);
  });

  it('pays the mana of the chosen cost and names the way', async () => {
    start(RIDDLER);
    render(<CastingOverlay />);

    fireEvent.click(screen.getByText(ALTERNATIVE_COST_LABELS.WARP));
    expect(screen.getByText(`Casting: ${RIDDLER.name} (${ALTERNATIVE_COST_LABELS.WARP})`)).toBeInTheDocument();
    fireEvent.click(screen.getByText('Cast'));

    await waitFor(() => expect(mockCastSpell).toHaveBeenCalled());
    const [objectId, payment, , , way] = mockCastSpell.mock.calls[0];
    expect(objectId).toBe(RIDDLER.objectId);
    expect(payment).toHaveLength(2);
    expect(way).toBe(CastWay.WARP);
  });

  it('names the mana cost when the card in hand also has another cost, so the server does not ask', async () => {
    useGameStore.setState((state) => ({
      gameState: { ...state.gameState!, players: [{ ...state.gameState!.players[0], manaPool: {
        ...ONE_BLUE_ONE_GREEN, blue: { unrestricted: 2 }, colorless: { unrestricted: 3 },
      } }] },
    }));
    start(RIDDLER);
    render(<CastingOverlay />);

    fireEvent.click(screen.getByText('Cast'));

    await waitFor(() => expect(mockCastSpell).toHaveBeenCalled());
    expect(mockCastSpell.mock.calls[0][4]).toBe(CastWay.NORMAL);
  });
});
