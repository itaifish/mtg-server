import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { CombatPanel } from '../CombatPanel';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import { GameStatus, LegalActionType } from '@/types/enums';
import type { PermanentInfo } from '@/types/api';
import type { PlayerInfo } from '@/types/models';

const mockDeclareAttackers = vi.fn();

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({
    declareAttackers: mockDeclareAttackers,
    declareBlockers: vi.fn(),
    isLoading: false,
  }),
}));

const ME = 'p1';
const OPPONENT = 'p2';
const BEARS = 10;
const TEFERI = 11;
const LOYALTY = 4;
const WALKER_LABEL = "Teferi, Time Raveler (Bob's planeswalker, loyalty 4)";

function player(playerId: string, name: string): PlayerInfo {
  return { playerId, name, lifeTotal: 20, ready: true, handSize: 7, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 };
}

function creature(objectId: number, name: string, overrides: Partial<PermanentInfo> = {}): PermanentInfo {
  return {
    objectId, name, oracleId: `oracle-${objectId}`, controller: ME, owner: ME,
    cardTypes: ['Creature'], subtypes: [], tapped: false, summoningSick: false,
    damageMarked: 0, counters: [], keywords: [], power: 2, toughness: 2,
    ...overrides,
  };
}

function planeswalker(): PermanentInfo {
  return {
    ...creature(TEFERI, 'Teferi, Time Raveler', { controller: OPPONENT, owner: OPPONENT }),
    cardTypes: ['Planeswalker'],
    loyalty: LOYALTY,
  };
}

function askForAttackers() {
  useGameStore.setState({
    legalActions: [{
      actionType: LegalActionType.DECLARE_ATTACKERS,
      attackers: [BEARS],
      attackTargets: [{ playerId: OPPONENT }, { playerId: OPPONENT, planeswalkerId: TEFERI }],
    }],
  });
}

describe('CombatPanel attack targets', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ gameId: 'g1', playerId: ME });
    useGameStore.setState({
      gameState: {
        gameId: 'g1', status: GameStatus.IN_PROGRESS, players: [player(ME, 'Alice'), player(OPPONENT, 'Bob')],
        turnNumber: 3, actionCount: 0, priorityPlayerId: ME, activePlayerId: ME,
        battlefield: [creature(BEARS, 'Grizzly Bears'), planeswalker()],
      },
    });
  });

  it('offers the opponent and the planeswalker for each attacker', async () => {
    const user = userEvent.setup();
    askForAttackers();
    render(<CombatPanel />);

    expect(screen.queryByLabelText('Grizzly Bears attacks')).not.toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: /Grizzly Bears/ }));

    const choice = screen.getByLabelText('Grizzly Bears attacks');
    expect(choice).toHaveValue(`player:${OPPONENT}`);
    expect(screen.getByRole('option', { name: 'Bob' })).toBeInTheDocument();
    expect(screen.getByRole('option', { name: WALKER_LABEL })).toBeInTheDocument();
  });

  it('sends the chosen planeswalker and names it in the confirmation', async () => {
    const user = userEvent.setup();
    askForAttackers();
    render(<CombatPanel />);

    await user.click(screen.getByRole('button', { name: /Grizzly Bears/ }));
    await user.selectOptions(screen.getByLabelText('Grizzly Bears attacks'), `planeswalker:${TEFERI}`);
    await user.click(screen.getByRole('button', { name: 'Confirm Attackers (1)' }));

    expect(screen.getByText(`Attack with Grizzly Bears (2/2) against ${WALKER_LABEL}. This cannot be undone.`)).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Declare Attackers' }));

    expect(mockDeclareAttackers).toHaveBeenCalledWith([{
      objectId: BEARS,
      targetPlayerId: OPPONENT,
      targetPlaneswalkerId: TEFERI,
    }]);
  });
});
