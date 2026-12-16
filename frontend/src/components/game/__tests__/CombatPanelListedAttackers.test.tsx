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
const WALL = 11;
const NEW_ELF = 12;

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

function askForAttackers(attackers?: number[]) {
  useGameStore.setState({ legalActions: [{ actionType: LegalActionType.DECLARE_ATTACKERS, attackers }] });
}

const attackerButton = (name: RegExp) => screen.queryByRole('button', { name });

describe('CombatPanel with the server\'s list of attackers', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ gameId: 'g1', playerId: ME });
    useGameStore.setState({
      gameState: {
        gameId: 'g1', status: GameStatus.IN_PROGRESS, players: [player(ME, 'Alice'), player(OPPONENT, 'Bob')],
        turnNumber: 3, actionCount: 0, priorityPlayerId: ME, activePlayerId: ME,
        battlefield: [
          creature(BEARS, 'Grizzly Bears'),
          creature(WALL, 'Wall of Omens', { keywords: ['Defender'] }),
          creature(NEW_ELF, 'Llanowar Elves', { summoningSick: true }),
        ],
      },
    });
  });

  it('offers only the creatures the server lists', () => {
    askForAttackers([BEARS]);

    render(<CombatPanel />);

    expect(attackerButton(/Grizzly Bears/)).toBeInTheDocument();
    expect(attackerButton(/Wall of Omens/)).not.toBeInTheDocument();
    expect(attackerButton(/Llanowar Elves/)).not.toBeInTheDocument();
  });

  it('lets the table choose only those creatures', () => {
    askForAttackers([BEARS]);

    render(<CombatPanel />);

    expect(useUiStore.getState().combatSelectionMode).toBe('attackers');
    expect([...useUiStore.getState().eligibleAttackerIds]).toEqual([BEARS]);
  });

  it('offers a listed creature that the client would have ruled out', () => {
    askForAttackers([NEW_ELF]);

    render(<CombatPanel />);

    expect(attackerButton(/Llanowar Elves/)).toBeInTheDocument();
    expect(attackerButton(/Grizzly Bears/)).not.toBeInTheDocument();
  });

  it('says that no creature can attack when the list is empty', () => {
    askForAttackers([]);

    render(<CombatPanel />);

    expect(screen.getByText('No eligible attackers.')).toBeInTheDocument();
  });

  it('declares only listed creatures, though another one was picked before it left the list', async () => {
    const user = userEvent.setup();
    askForAttackers([BEARS]);
    render(<CombatPanel />);
    await user.click(screen.getByRole('button', { name: /Grizzly Bears/ }));
    useUiStore.getState().toggleDeclaredAttacker(WALL);

    await user.click(await screen.findByRole('button', { name: 'Confirm Attackers (1)' }));
    await user.click(screen.getByRole('button', { name: 'Declare Attackers' }));

    expect(mockDeclareAttackers).toHaveBeenCalledWith([{ objectId: BEARS, targetPlayerId: OPPONENT }]);
  });

  it('falls back to the untapped creatures that are not summoning sick for a server that sends no list', () => {
    askForAttackers();

    render(<CombatPanel />);

    expect(attackerButton(/Grizzly Bears/)).toBeInTheDocument();
    expect(attackerButton(/Wall of Omens/)).toBeInTheDocument();
    expect(attackerButton(/Llanowar Elves/)).not.toBeInTheDocument();
  });
});
