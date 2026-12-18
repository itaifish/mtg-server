import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { GamePage } from '../GamePage';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameStatus } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({
    concede: vi.fn(), declareAttackers: vi.fn(), declareBlockers: vi.fn(), activateManaAbility: vi.fn(),
    castSpell: vi.fn(), passPriority: vi.fn(), playLand: vi.fn(), chooseFirstPlayer: vi.fn(),
    keepHand: vi.fn(), mulligan: vi.fn(), isLoading: false, error: null,
  }),
}));

vi.mock('@/api/hooks', () => {
  const client = {};
  return { useApiClient: () => client };
});

vi.mock('@/theme', async () => {
  const { defaultTheme } = await import('@/theme/defaultTheme');
  return {
    useTheme: () => ({ theme: defaultTheme, setTheme: vi.fn(), availableThemes: [defaultTheme] }),
    ThemeProvider: ({ children }: { children: React.ReactNode }) => <>{children}</>,
    defaultTheme,
  };
});

const finished: GetGameStateResponse = {
  gameId: 'g1',
  status: GameStatus.FINISHED,
  players: [
    { playerId: 'p1', name: 'Alice', lifeTotal: 20, ready: true, handSize: 0, librarySize: 50, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 },
    { playerId: 'p2', name: 'Bob', lifeTotal: 0, ready: true, handSize: 0, librarySize: 50, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 },
  ],
  turnNumber: 13,
  actionCount: 2,
  pendingDecision: { playerId: 'p1', prompt: 'Order your triggered abilities for the stack.', decision: { yesNo: {} } },
};

function renderGamePage() {
  return render(
    <MemoryRouter initialEntries={['/game/g1']}>
      <Routes>
        <Route path="/game/:gameId" element={<GamePage />} />
      </Routes>
    </MemoryRouter>,
  );
}

describe('GamePage after the game is over', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    useLobbyStore.setState({ gameId: 'g1', playerId: 'p1' });
    useGameStore.setState({ startPolling: vi.fn(), stopPolling: vi.fn(), submitAction: vi.fn() });
  });

  it('does not ask a question the finished game left in the state', () => {
    useGameStore.setState({ gameState: finished, legalActions: [] });

    renderGamePage();

    expect(screen.queryByRole('dialog', { name: 'Game decision' })).not.toBeInTheDocument();
    expect(screen.getByRole('dialog', { name: 'Game over' })).toBeInTheDocument();
  });
});
