import { beforeEach, describe, expect, it, vi } from 'vitest';
import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import type { MtgApiClient } from '@/api/client';
import { GamePage } from '@/components/game/GamePage';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import { GameStatus } from '@/types/enums';
import type { GetGameStateResponse, MatchResponse } from '@/types/api';
import { ALICE, BOB, FIRST_GAME, sideboardingMatch, testDeck } from './fixtures';

const SUBMIT_DECK = 'Submit deck';
const MOST_TABS = 60;

const { client } = vi.hoisted(() => ({ client: {} as Record<string, unknown> }));

vi.mock('@/api/hooks', () => ({ useApiClient: () => client }));

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({ passPriority: vi.fn(), isLoading: false, error: null }),
}));

vi.mock('@/components/game3d', () => ({ GameBoard: () => null }));

vi.mock('@/theme', async () => {
  const { defaultTheme } = await import('@/theme/defaultTheme');
  return {
    useTheme: () => ({ theme: defaultTheme, setTheme: vi.fn(), availableThemes: [defaultTheme] }),
    ThemeProvider: ({ children }: { children: React.ReactNode }) => <>{children}</>,
    defaultTheme,
  };
});

function player(playerId: string, name: string, lifeTotal: number) {
  return { playerId, name, lifeTotal, ready: true, handSize: 0, librarySize: 40, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 };
}

const gameOne: GetGameStateResponse = {
  gameId: FIRST_GAME,
  status: GameStatus.FINISHED,
  players: [{ ...player(ALICE, 'Alice', 0), hasLost: true }, player(BOB, 'Bob', 14)],
  turnNumber: 7,
  actionCount: 30,
};

function renderGamePage() {
  return render(
    <MemoryRouter initialEntries={[`/game/${FIRST_GAME}`]}>
      <Routes>
        <Route path="/game/:gameId" element={<GamePage />} />
      </Routes>
    </MemoryRouter>,
  );
}

describe('the keyboard path from game over to sideboarding (WCAG 2.1.1, 2.4.3)', () => {
  beforeEach(() => {
    for (const key of Object.keys(client)) delete client[key];
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useGameStore.setState({ gameState: gameOne, legalActions: [], startPolling: vi.fn(), stopPolling: vi.fn() });
    useLobbyStore.getState().reset();
    useLobbyStore.setState({ gameId: FIRST_GAME, playerId: ALICE, playerName: 'Alice' });
  });

  it('moves focus from the game over screen into sideboarding, and submits the deck with keys only', async () => {
    const user = userEvent.setup();
    let showMatch: (response: MatchResponse) => void = () => {};
    const submitMatchDeck = vi.fn().mockResolvedValue({ match: sideboardingMatch() });
    Object.assign(client, {
      getMatch: vi.fn().mockReturnValueOnce(new Promise<MatchResponse>((resolve) => { showMatch = resolve; })),
      submitMatchDeck,
    } satisfies Partial<Record<keyof MtgApiClient, unknown>>);
    renderGamePage();

    expect(screen.getByRole('dialog', { name: 'Game over' })).toContainElement(document.activeElement as HTMLElement);

    await act(async () => showMatch({ match: sideboardingMatch() }));

    const sideboarding = await screen.findByRole('dialog', { name: 'Sideboarding' });
    expect(screen.queryByRole('dialog', { name: 'Game over' })).not.toBeInTheDocument();
    expect(document.activeElement).toBe(screen.getByRole('heading', { name: 'Sideboarding for game 2' }));

    const submit = screen.getByRole('button', { name: SUBMIT_DECK });
    for (let presses = 0; presses < MOST_TABS && document.activeElement !== submit; presses++) {
      await user.tab();
      expect(sideboarding).toContainElement(document.activeElement as HTMLElement);
    }
    expect(document.activeElement).toBe(submit);

    await user.keyboard('{Enter}');

    expect(submitMatchDeck).toHaveBeenCalledWith(expect.objectContaining({ gameId: FIRST_GAME, playerId: ALICE, deck: testDeck() }));
  });

  it('keeps Tab inside sideboarding when it wraps past the last control', async () => {
    const user = userEvent.setup();
    Object.assign(client, {
      getMatch: vi.fn().mockResolvedValue({ match: sideboardingMatch() }),
    } satisfies Partial<Record<keyof MtgApiClient, unknown>>);
    renderGamePage();
    const sideboarding = await screen.findByRole('dialog', { name: 'Sideboarding' });

    await user.tab({ shift: true });
    expect(sideboarding).toContainElement(document.activeElement as HTMLElement);
    expect(document.activeElement).toBe(screen.getByRole('button', { name: SUBMIT_DECK }));
    await user.tab();
    expect(sideboarding).toContainElement(document.activeElement as HTMLElement);
  });
});
