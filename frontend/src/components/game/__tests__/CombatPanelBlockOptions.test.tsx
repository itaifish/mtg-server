import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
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
const FROG = 20;
const BEAR = 21;
const GRISELBRAND = 30;
const RAKDOS_GUILDMAGE = 31;
const KNIGHT = 32;
const MENACE_MINIMUM = 2;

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

describe('CombatPanel blocks from the server list', () => {
  beforeEach(() => {
    declareBlockers.mockClear();
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ gameId: 'g1', playerId: ME });
  });

  it('offers the blocks the server lists even where flying would rule them out', () => {
    blockStep(
      [creature(FROG, 'Psychic Frog', ME), creature(GRISELBRAND, 'Griselbrand', OPPONENT, ['Flying'])],
      [GRISELBRAND],
      [{ attackerId: GRISELBRAND, blockerIds: [FROG], minimumBlockers: 1 }],
    );
    render(<CombatPanel />);

    expect(screen.getByRole('button', { name: /Psychic Frog blocks Griselbrand/ })).toBeInTheDocument();
  });

  it('does not offer a block on an attacker with protection the server leaves out', () => {
    blockStep(
      [creature(FROG, 'Psychic Frog', ME), creature(BEAR, 'Grizzly Bears', ME), creature(KNIGHT, 'Black Knight', OPPONENT, ['Protection from blue'])],
      [KNIGHT],
      [{ attackerId: KNIGHT, blockerIds: [BEAR], minimumBlockers: 1 }],
    );
    render(<CombatPanel />);

    expect(screen.getByRole('group', { name: 'Psychic Frog blocks' })).toHaveTextContent('cannot block any attacker');
    expect(screen.getByRole('button', { name: /Grizzly Bears blocks Black Knight/ })).toBeInTheDocument();
  });

  it('does not offer a menace attacker when only one creature can block it', () => {
    blockStep(
      [creature(FROG, 'Psychic Frog', ME), creature(RAKDOS_GUILDMAGE, 'Rakdos Guildmage', OPPONENT, ['Menace'])],
      [RAKDOS_GUILDMAGE],
      [{ attackerId: RAKDOS_GUILDMAGE, blockerIds: [FROG], minimumBlockers: MENACE_MINIMUM }],
    );
    render(<CombatPanel />);

    expect(screen.queryByRole('button', { name: /blocks Rakdos Guildmage/ })).not.toBeInTheDocument();
    expect(screen.getByRole('group', { name: 'Psychic Frog blocks' })).toHaveTextContent('cannot block any attacker');
  });

  it('holds back a menace block with one creature and explains it, then sends it with two', async () => {
    blockStep(
      [creature(FROG, 'Psychic Frog', ME), creature(BEAR, 'Grizzly Bears', ME), creature(RAKDOS_GUILDMAGE, 'Rakdos Guildmage', OPPONENT, ['Menace'])],
      [RAKDOS_GUILDMAGE],
      [{ attackerId: RAKDOS_GUILDMAGE, blockerIds: [FROG, BEAR], minimumBlockers: MENACE_MINIMUM }],
    );
    render(<CombatPanel />);

    const frogBlock = screen.getByRole('button', { name: /Psychic Frog blocks Rakdos Guildmage/ });
    expect(frogBlock).toHaveTextContent('needs 2 blockers');
    await userEvent.click(frogBlock);

    expect(screen.getByRole('alert')).toHaveTextContent('Rakdos Guildmage can be blocked only by 2 or more creatures. Add 1 more or remove the block.');
    expect(screen.getByRole('button', { name: 'Confirm Blockers (1)' })).toBeDisabled();

    await userEvent.click(screen.getByRole('button', { name: /Grizzly Bears blocks Rakdos Guildmage/ }));
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Confirm Blockers (2)' }));

    expect(declareBlockers).toHaveBeenCalledWith([
      { objectId: FROG, blockingId: RAKDOS_GUILDMAGE },
      { objectId: BEAR, blockingId: RAKDOS_GUILDMAGE },
    ]);
  });

  it('confirms no blocks on a menace attacker', async () => {
    blockStep(
      [creature(FROG, 'Psychic Frog', ME), creature(BEAR, 'Grizzly Bears', ME), creature(RAKDOS_GUILDMAGE, 'Rakdos Guildmage', OPPONENT, ['Menace'])],
      [RAKDOS_GUILDMAGE],
      [{ attackerId: RAKDOS_GUILDMAGE, blockerIds: [FROG, BEAR], minimumBlockers: MENACE_MINIMUM }],
    );
    render(<CombatPanel />);

    await userEvent.click(screen.getByRole('button', { name: 'Confirm Blockers (0)' }));
    expect(declareBlockers).toHaveBeenCalledWith([]);
  });
});
