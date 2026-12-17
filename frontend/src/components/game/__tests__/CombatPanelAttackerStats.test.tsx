import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen } from '@testing-library/react';
import { CombatPanel } from '../CombatPanel';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import { LegalActionType, GameStatus } from '@/types/enums';
import type { BlockOption, PlayerInfo } from '@/types/models';
import type { PermanentInfo } from '@/types/api';

const declareBlockers = vi.fn();

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({ declareAttackers: vi.fn(), declareBlockers, isLoading: false }),
}));

vi.mock('@/api/hooks', () => {
  const client = {};
  return { useApiClient: () => client };
});

const ME = 'p1';
const OPPONENT = 'p2';
const BEAR = 21;
const OCELOT = 33;
const SECOND_BEAR = 22;

const players: PlayerInfo[] = [
  { playerId: ME, name: 'Bob', lifeTotal: 20, ready: true, handSize: 7, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 },
  { playerId: OPPONENT, name: 'Alice', lifeTotal: 20, ready: true, handSize: 7, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 },
];

const creature = (objectId: number, name: string, controller: string, keywords: string[] = []): PermanentInfo => ({
  objectId, name, oracleId: `oracle-${objectId}`, controller, owner: controller,
  cardTypes: ['Creature'], subtypes: [], tapped: false, summoningSick: false,
  damageMarked: 0, counters: [], keywords, power: 2, toughness: 2,
});

function blockStep(battlefield: PermanentInfo[], attackerIds: number[], blockOptions: BlockOption[]) {
  useGameStore.setState({
    gameState: {
      gameId: 'g1', status: GameStatus.IN_PROGRESS, players,
      turnNumber: 3, actionCount: 0, priorityPlayerId: ME, activePlayerId: OPPONENT,
      battlefield,
      combat: { attackers: attackerIds.map((objectId) => ({ objectId, targetPlayerId: ME })), blockers: [] },
    },
    legalActions: [{ actionType: LegalActionType.DECLARE_BLOCKERS, blockOptions }],
  });
}

describe('CombatPanel block buttons', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ gameId: 'g1', playerId: ME });
  });

  it('shows the power, toughness and combat keywords of the attacker each block is against', () => {
    const ocelot = { ...creature(OCELOT, 'Ocelot Pride', OPPONENT, ['FirstStrike', 'Lifelink']), power: 1, toughness: 1, effectivePower: 3, effectiveToughness: 3 };
    blockStep([creature(BEAR, 'Grizzly Bears', ME), ocelot], [OCELOT], [{ attackerId: OCELOT, blockerIds: [BEAR], minimumBlockers: 1 }]);
    render(<CombatPanel />);

    expect(screen.getByRole('button', { name: 'Grizzly Bears blocks Ocelot Pride 3/3 (first strike, lifelink)' })).toBeInTheDocument();
  });

  it('puts menace and the number of blockers it needs in one note', () => {
    const moonshadow = { ...creature(OCELOT, 'Moonshadow', OPPONENT, ['Menace']), power: 1, toughness: 1 };
    blockStep(
      [creature(BEAR, 'Grizzly Bears', ME), creature(SECOND_BEAR, 'Runeclaw Bear', ME), moonshadow],
      [OCELOT],
      [{ attackerId: OCELOT, blockerIds: [BEAR, SECOND_BEAR], minimumBlockers: 2 }],
    );
    render(<CombatPanel />);

    expect(screen.getByRole('button', { name: 'Grizzly Bears blocks Moonshadow 1/1 (menace, needs 2 blockers)' })).toBeInTheDocument();
  });
});
