import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { GamePage } from '../GamePage';
import { useManaTap } from '../GameInteractionContext';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import { GamePhase, GameStatus } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import {
  FOOD_A, FOOD_B, GOOSE_A, GOOSE_MANA_INDEX, goose, permanent,
} from '@/utils/__tests__/gooseFoodFixtures';

const CLICK_GOOSE = 'Click Gilded Goose';
const mockActivateManaAbility = vi.fn();

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({
    concede: vi.fn(),
    declareAttackers: vi.fn(),
    declareBlockers: vi.fn(),
    activateManaAbility: mockActivateManaAbility,
    castSpell: vi.fn(),
    passPriority: vi.fn(),
    playLand: vi.fn(),
    chooseFirstPlayer: vi.fn(),
    keepHand: vi.fn(),
    mulligan: vi.fn(),
    revealOpeningHand: vi.fn(),
    setAutoPass: vi.fn(),
    isLoading: false,
    error: null,
  }),
}));

vi.mock('@/components/game3d', () => ({
  GameBoard: function GameBoard() {
    const tapMana = useManaTap();
    return <button onClick={() => tapMana(GOOSE_A)}>{CLICK_GOOSE}</button>;
  },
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

const state: GetGameStateResponse = {
  gameId: 'g1',
  status: GameStatus.IN_PROGRESS,
  players: [
    { playerId: 'p1', name: 'Alice', lifeTotal: 20, ready: true, handSize: 7, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 },
    { playerId: 'p2', name: 'Bob', lifeTotal: 20, ready: true, handSize: 7, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 },
  ],
  turnNumber: 2,
  actionCount: 3,
  phase: GamePhase.PRECOMBAT_MAIN,
  priorityPlayerId: 'p1',
  activePlayerId: 'p1',
  battlefield: [
    permanent(GOOSE_A, 'Gilded Goose', ['Creature']),
    permanent(FOOD_A, 'Food', ['Artifact']),
    permanent(FOOD_B, 'Food', ['Artifact']),
  ],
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

describe('GamePage battlefield mana tap', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ gameId: 'g1', playerId: 'p1' });
    useGameStore.setState({ startPolling: vi.fn(), stopPolling: vi.fn(), submitAction: vi.fn() });
  });

  it('sends the only Food a clicked Goose can sacrifice', async () => {
    useGameStore.setState({ gameState: state, legalActions: [goose(GOOSE_A, [FOOD_B])] });
    renderGamePage();
    await userEvent.setup().click(screen.getByRole('button', { name: CLICK_GOOSE }));

    expect(mockActivateManaAbility).toHaveBeenCalledWith(GOOSE_A, GOOSE_MANA_INDEX, FOOD_B);
  });

  it('asks which Food a clicked Goose sacrifices when there are two', async () => {
    const user = userEvent.setup();
    useGameStore.setState({ gameState: state, legalActions: [goose(GOOSE_A, [FOOD_A, FOOD_B])] });
    renderGamePage();
    await user.click(screen.getByRole('button', { name: CLICK_GOOSE }));

    expect(mockActivateManaAbility).not.toHaveBeenCalled();
    expect(screen.getByRole('group', { name: 'Sacrifice which permanent for Gilded Goose?' })).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: `Sacrifice Food #${FOOD_A}` }));

    expect(mockActivateManaAbility).toHaveBeenCalledWith(GOOSE_A, GOOSE_MANA_INDEX, FOOD_A);
  });
});
