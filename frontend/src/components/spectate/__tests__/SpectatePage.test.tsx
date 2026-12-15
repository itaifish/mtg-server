import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, within } from '@testing-library/react';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { SpectatePage, SPECTATING_LABEL } from '../SpectatePage';
import { WATCH_ROUTE, watchPath } from '../watchLink';
import { useGameStore } from '@/stores/gameStore';
import { GameStatus } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';

const client = { getGameState: vi.fn() };

vi.mock('@/api/hooks', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/api/hooks')>()),
  useApiClient: () => client,
}));
vi.mock('@/components/game3d', () => ({ GameBoard: () => <div data-testid="board" /> }));

function player(playerId: string, name: string) {
  return { playerId, name, lifeTotal: 20, ready: true, handSize: 7, librarySize: 50, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 };
}

const watchedState: GetGameStateResponse = {
  gameId: 'g1',
  status: GameStatus.IN_PROGRESS,
  players: [player('p1', 'Alice'), player('p2', 'Bob')],
  turnNumber: 3,
  actionCount: 20,
  activePlayerId: 'p1',
  priorityPlayerId: 'p1',
  graveyards: [{ playerId: 'p2', cards: [{ objectId: 7, name: 'Lightning Bolt', oracleId: 'bolt', cardTypes: ['Instant'], manaValue: 1 }] }],
  stack: [{ objectId: 9, name: 'Thoughtseize', oracleId: 'ts', controller: 'p1' }],
  recentEvents: [{ sequence: 1, text: 'Alice began turn 3' }],
};

function renderWatch(gameId = 'g1') {
  return render(
    <MemoryRouter initialEntries={[watchPath(gameId)]}>
      <Routes>
        <Route path={WATCH_ROUTE} element={<SpectatePage />} />
      </Routes>
    </MemoryRouter>,
  );
}

describe('SpectatePage', () => {
  beforeEach(() => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    client.getGameState.mockReset();
    client.getGameState.mockResolvedValue(watchedState);
    useGameStore.getState().reset();
  });

  afterEach(() => {
    useGameStore.getState().reset();
    vi.useRealTimers();
  });

  it('polls the game with no player and shows the Spectating badge', async () => {
    renderWatch();

    expect(await screen.findByText('Alice began turn 3', {}, { timeout: 2000 })).toBeInTheDocument();
    expect(screen.getAllByRole('status')[0]).toHaveTextContent(SPECTATING_LABEL);
    expect(client.getGameState).toHaveBeenCalledWith({ gameId: 'g1', playerId: undefined });
  });

  it('shows the graveyards, the stack and both players', async () => {
    renderWatch();

    const graveyards = await screen.findByRole('region', { name: 'Graveyards' });
    expect(within(graveyards).getByText('Lightning Bolt')).toBeInTheDocument();
    expect(within(screen.getByRole('region', { name: 'Stack' })).getByText('Thoughtseize')).toBeInTheDocument();
    expect(screen.getAllByText('Alice').length).toBeGreaterThan(0);
    expect(screen.getAllByText('Bob').length).toBeGreaterThan(0);
  });

  it('has no action controls', async () => {
    renderWatch();
    await screen.findByText('Alice began turn 3');

    for (const name of [/pass/i, /concede/i, /keep/i, /mulligan/i, /attack/i, /confirm/i]) {
      expect(screen.queryByRole('button', { name })).not.toBeInTheDocument();
    }
  });

  it('says so when the game cannot be loaded', async () => {
    client.getGameState.mockRejectedValue(new Error('game not found'));
    renderWatch('missing');

    expect(await screen.findByText(/Could not load game missing: game not found/)).toBeInTheDocument();
  });
});
