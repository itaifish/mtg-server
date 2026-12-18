import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { CastingOverlay } from '../CastingOverlay';
import { useGameStore } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { CastWay, GameStatus, LegalActionType } from '@/types/enums';
import type { CardInfo, GetGameStateResponse } from '@/types/api';
import type { LegalAction, ManaPoolInfo } from '@/types/models';
import { ALTERNATIVE_COST_LABELS, alternativeCostCondition } from '../alternativeCost';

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

const ME = 'p1';
const SPECTACLE_COST = ['{R}'];
const SPECTACLE_CONDITION = 'You can pay the spectacle cost because an opponent lost life this turn.';

const SKEWER: CardInfo = {
  objectId: 21,
  name: 'Skewer the Critics',
  oracleId: 'skewer',
  cardTypes: ['Sorcery'],
  manaCost: ['{2}', '{R}'],
  manaValue: 3,
};

const NO_MANA = { unrestricted: 0 };
const ONE_RED: ManaPoolInfo = {
  white: NO_MANA, blue: NO_MANA, black: NO_MANA, red: { unrestricted: 1 }, green: NO_MANA, colorless: NO_MANA,
};

const CAST_SKEWER: LegalAction = {
  actionType: LegalActionType.CAST_SPELL,
  objectId: SKEWER.objectId,
  manaCost: SKEWER.manaCost,
  alternativeCosts: [{ castWay: CastWay.SPECTACLE, manaCost: SPECTACLE_COST }],
};

const GAME: GetGameStateResponse = {
  gameId: 'g1',
  status: GameStatus.IN_PROGRESS,
  players: [{
    playerId: ME, name: 'Alice', lifeTotal: 20, ready: true, handSize: 1, librarySize: 50,
    poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0, manaPool: ONE_RED,
  }],
  turnNumber: 3,
  actionCount: 0,
  priorityPlayerId: ME,
  activePlayerId: ME,
  hand: [SKEWER],
  battlefield: [],
};

function startSkewer(legalActions: LegalAction[]) {
  useGameStore.setState({ gameState: GAME, legalActions });
  useUiStore.setState({
    pendingCast: { objectId: SKEWER.objectId, cardName: SKEWER.name, manaValue: SKEWER.manaValue, manaCost: SKEWER.manaCost },
  });
  render(<CastingOverlay />);
}

describe('CastingOverlay with the spectacle cost', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ playerId: ME, gameId: 'g1' });
  });

  it('has words for every cast way', () => {
    for (const way of Object.values(CastWay)) {
      expect(ALTERNATIVE_COST_LABELS[way]).toMatch(/\S/);
    }
  });

  it('gives the condition of spectacle and none for a cost that is always available', () => {
    expect(alternativeCostCondition(CastWay.SPECTACLE)).toBe(SPECTACLE_CONDITION);
    expect(alternativeCostCondition(CastWay.FLASHBACK)).toBeUndefined();
  });

  it('names the spectacle button and says why the cost can be paid', () => {
    startSkewer([CAST_SKEWER]);

    const button = screen.getByRole('button', { name: /^Spectacle/ });
    expect(button).toHaveAttribute('title', SPECTACLE_CONDITION);
    expect(screen.getByText(SPECTACLE_CONDITION)).toBeInTheDocument();
  });

  it('says nothing about spectacle when the server does not list the cost', () => {
    startSkewer([{ ...CAST_SKEWER, alternativeCosts: undefined }]);

    expect(screen.queryByRole('button', { name: /^Spectacle/ })).not.toBeInTheDocument();
    expect(screen.queryByText(SPECTACLE_CONDITION)).not.toBeInTheDocument();
  });

  it('casts for the spectacle cost and sends the way', async () => {
    startSkewer([CAST_SKEWER]);
    expect(screen.getByText('Cast')).toBeDisabled();

    fireEvent.click(screen.getByRole('button', { name: /^Spectacle/ }));
    expect(screen.getByText(`Casting: ${SKEWER.name} (Spectacle)`)).toBeInTheDocument();
    expect(screen.getByText(SPECTACLE_CONDITION)).toBeInTheDocument();
    fireEvent.click(screen.getByText('Cast'));

    await waitFor(() => expect(mockCastSpell).toHaveBeenCalled());
    const [objectId, payment, , , way] = mockCastSpell.mock.calls[0];
    expect(objectId).toBe(SKEWER.objectId);
    expect(payment).toHaveLength(SPECTACLE_COST.length);
    expect(way).toBe(CastWay.SPECTACLE);
  });
});
