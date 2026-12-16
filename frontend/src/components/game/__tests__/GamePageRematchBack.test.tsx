import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import type { MtgApiClient } from '@/api/client';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameFormat, GameStatus } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import { GamePage, REMATCH_STARTING_MESSAGE } from '../GamePage';

const FINISHED = 'g1';
const OTHER_FINISHED = 'g0';
const NEW_LOBBY = 'new-lobby';
const ME = 'p1';
const LOBBY_PAGE = 'Lobby';
const NO_SEAT_TEXT = /this tab has no seat/i;
const NO_SETTLE = 0;

const { client } = vi.hoisted(() => ({ client: {} as Record<string, unknown> }));

vi.mock('@/api/hooks', () => ({ useApiClient: () => client }));

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({ passPriority: vi.fn(), isLoading: false, error: null }),
}));

vi.mock('@/components/lobby/rematch', async () => {
  const actual = await vi.importActual<typeof import('@/components/lobby/rematch')>('@/components/lobby/rematch');
  return {
    ...actual,
    startRematch: (api: MtgApiClient, gameId: string) =>
      actual.startRematch(api, gameId, () => new Promise<void>((resolve) => setTimeout(resolve, NO_SETTLE))),
  };
});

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

const finishedState: GetGameStateResponse = {
  gameId: FINISHED,
  status: GameStatus.FINISHED,
  players: [player(ME, 'Alice', 12), { ...player('p2', 'Bob', 0), hasLost: true }],
  turnNumber: 9,
  actionCount: 40,
};

function renderGamePage() {
  return render(
    <MemoryRouter initialEntries={[`/game/${FINISHED}`]}>
      <Routes>
        <Route path="/game/:gameId" element={<GamePage />} />
        <Route path="/" element={<p>{LOBBY_PAGE}</p>} />
      </Routes>
    </MemoryRouter>,
  );
}

/** Records whether the no-seat message was on screen at any time, however briefly. */
function watchForNoSeat(container: HTMLElement): { seen: () => boolean } {
  let seen = false;
  const observer = new MutationObserver(() => {
    if (NO_SEAT_TEXT.test(container.textContent ?? '')) seen = true;
  });
  observer.observe(container, { childList: true, subtree: true, characterData: true });
  return { seen: () => seen };
}

describe('GamePage for a finished game after its rematch', () => {
  beforeEach(() => {
    sessionStorage.clear();
    for (const key of Object.keys(client)) delete client[key];
    useGameStore.getState().reset();
    useGameStore.setState({
      gameState: finishedState,
      legalActions: [],
      startPolling: vi.fn(),
      stopPolling: vi.fn(),
    });
    useLobbyStore.getState().reset();
    useLobbyStore.setState({
      gameId: FINISHED,
      playerId: ME,
      playerName: 'Alice',
      lastSetup: { format: GameFormat.MODERN, gameName: 'Friday Night', decklist: [{ cardName: 'Mountain', count: 60 }], sideboard: [] },
    });
  });

  it('shows the links out, not a spinner, when the browser goes back to it', () => {
    useLobbyStore.setState({ gameId: NEW_LOBBY, playerId: 'p3' });

    renderGamePage();

    expect(screen.getByText(NO_SEAT_TEXT)).toBeInTheDocument();
    expect(screen.getByRole('link', { name: /watch this game/i })).toBeInTheDocument();
    expect(screen.getByRole('link', { name: /return to the lobby/i })).toBeInTheDocument();
    expect(screen.queryByText(REMATCH_STARTING_MESSAGE)).not.toBeInTheDocument();
  });

  it('shows no spinner while a rematch is pending for another finished game', () => {
    useLobbyStore.setState({ gameId: NEW_LOBBY, playerId: 'p3', rematchPendingFor: OTHER_FINISHED });

    renderGamePage();

    expect(screen.getByText(NO_SEAT_TEXT)).toBeInTheDocument();
    expect(screen.queryByText(REMATCH_STARTING_MESSAGE)).not.toBeInTheDocument();
  });

  it('goes from the spinner to the lobby without the no-seat message, and leaves no rematch pending', async () => {
    const user = userEvent.setup();
    Object.assign(client, {
      getMatch: vi.fn().mockRejectedValue(new Error('no match')),
      offerRematch: vi.fn().mockResolvedValue({}),
      createGame: vi.fn().mockResolvedValue({ gameId: NEW_LOBBY, playerId: 'p3', playerToken: 'secret' }),
      leaveGame: vi.fn().mockResolvedValue({}),
    } satisfies Partial<Record<keyof MtgApiClient, unknown>>);
    const { container } = renderGamePage();
    const noSeat = watchForNoSeat(container);

    await user.click(screen.getByRole('button', { name: /rematch/i }));

    expect(await screen.findByText(LOBBY_PAGE)).toBeInTheDocument();
    expect(noSeat.seen()).toBe(false);
    expect(useLobbyStore.getState().gameId).toBe(NEW_LOBBY);
    expect(useLobbyStore.getState().rematchPendingFor).toBeNull();
  });
});
