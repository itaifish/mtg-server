import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen } from '@testing-library/react';
import { CombatPanel } from '../CombatPanel';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import { LegalActionType, GameStatus } from '@/types/enums';
import type { PlayerInfo } from '@/types/models';
import type { PermanentInfo } from '@/types/api';

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({ declareAttackers: vi.fn(), declareBlockers: vi.fn(), isLoading: false }),
}));

vi.mock('@/api/hooks', () => {
  const client = {};
  return { useApiClient: () => client };
});

const ME = 'p1';
const OPPONENT = 'p2';
const FROG = 20;
const GRISELBRAND = 30;
const RIDER = 31;

const players: PlayerInfo[] = [
  { playerId: ME, name: 'Bob', lifeTotal: 20, ready: true, handSize: 7, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 },
  { playerId: OPPONENT, name: 'Alice', lifeTotal: 20, ready: true, handSize: 7, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 },
];

const creature = (objectId: number, name: string, controller: string, keywords: string[] = []): PermanentInfo => ({
  objectId, name, oracleId: `oracle-${objectId}`, controller, owner: controller,
  cardTypes: ['Creature'], subtypes: [], tapped: false, summoningSick: false,
  damageMarked: 0, counters: [], keywords, power: 2, toughness: 2,
});

describe('CombatPanel blocks against a flier', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ gameId: 'g1', playerId: ME });
  });

  it('offers a creature without flying or reach only the attackers it can block', () => {
    useGameStore.setState({
      gameState: {
        gameId: 'g1', status: GameStatus.IN_PROGRESS, players,
        turnNumber: 3, actionCount: 0, priorityPlayerId: ME, activePlayerId: OPPONENT,
        battlefield: [
          creature(FROG, 'Psychic Frog', ME),
          creature(GRISELBRAND, 'Griselbrand', OPPONENT, ['Flying', 'Lifelink']),
          creature(RIDER, 'Allosaurus Rider', OPPONENT),
        ],
        combat: { attackers: [{ objectId: GRISELBRAND, targetPlayerId: ME }, { objectId: RIDER, targetPlayerId: ME }], blockers: [] },
      },
      legalActions: [{ actionType: LegalActionType.DECLARE_BLOCKERS }],
    });
    render(<CombatPanel />);

    expect(screen.getByRole('button', { name: /Psychic Frog blocks Allosaurus Rider/ })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /blocks Griselbrand/ })).not.toBeInTheDocument();
  });

  it('says so when a creature can block none of the attackers', () => {
    useGameStore.setState({
      gameState: {
        gameId: 'g1', status: GameStatus.IN_PROGRESS, players,
        turnNumber: 3, actionCount: 0, priorityPlayerId: ME, activePlayerId: OPPONENT,
        battlefield: [creature(FROG, 'Psychic Frog', ME), creature(GRISELBRAND, 'Griselbrand', OPPONENT, ['Flying'])],
        combat: { attackers: [{ objectId: GRISELBRAND, targetPlayerId: ME }], blockers: [] },
      },
      legalActions: [{ actionType: LegalActionType.DECLARE_BLOCKERS }],
    });
    render(<CombatPanel />);

    expect(screen.getByRole('group', { name: 'Psychic Frog blocks' })).toHaveTextContent('cannot block any attacker');
    expect(screen.getByRole('button', { name: 'Confirm Blockers (0)' })).toBeInTheDocument();
  });
});
