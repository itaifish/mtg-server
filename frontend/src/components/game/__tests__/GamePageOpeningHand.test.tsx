import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { GamePage } from '../GamePage';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GamePhase, GameStatus, LegalActionType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';

const mockRevealOpeningHand = vi.fn();

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({
    concede: vi.fn(),
    declareAttackers: vi.fn(),
    declareBlockers: vi.fn(),
    activateManaAbility: vi.fn(),
    castSpell: vi.fn(),
    passPriority: vi.fn(),
    playLand: vi.fn(),
    chooseFirstPlayer: vi.fn(),
    keepHand: vi.fn(),
    mulligan: vi.fn(),
    revealOpeningHand: mockRevealOpeningHand,
    isLoading: false,
    error: null,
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

const DESCRIPTION = 'Begin the game with Leyline of the Guildpact on the battlefield';

const baseState: GetGameStateResponse = {
  gameId: 'g1',
  status: GameStatus.IN_PROGRESS,
  players: [
    { playerId: 'p1', name: 'Alice', lifeTotal: 20, ready: true, handSize: 7, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 },
    { playerId: 'p2', name: 'Bob', lifeTotal: 20, ready: true, handSize: 7, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 },
  ],
  turnNumber: 1,
  actionCount: 2,
  phase: GamePhase.UNTAP,
  priorityPlayerId: 'p1',
  activePlayerId: 'p1',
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

describe('GamePage opening hand', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useGameStore.getState().reset();
    useLobbyStore.setState({ gameId: 'g1', playerId: 'p1' });
    useGameStore.setState({
      startPolling: vi.fn(),
      stopPolling: vi.fn(),
      submitAction: vi.fn(),
    });
  });

  it('shows the opening hand actions while the first turn has not started', () => {
    useGameStore.setState({
      gameState: baseState,
      legalActions: [
        { actionType: LegalActionType.REVEAL_OPENING_HAND, objectId: 11, description: DESCRIPTION },
      ],
    });
    renderGamePage();

    expect(screen.getByRole('region', { name: 'Opening hand' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: DESCRIPTION })).toBeInTheDocument();
  });
});
