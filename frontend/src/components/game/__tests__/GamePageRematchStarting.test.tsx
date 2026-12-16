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
const NEW_LOBBY = 'new-lobby';
const ME = 'p1';
const OFFER_FAILURE = 'the offer was refused';
const NO_SEAT_TEXT = /this tab has no seat/i;

const { client } = vi.hoisted(() => ({ client: {} as Record<string, unknown> }));

vi.mock('@/api/hooks', () => ({ useApiClient: () => client }));

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({ passPriority: vi.fn(), isLoading: false, error: null }),
}));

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

/** A promise the test settles by hand, to look at the page while a request is open. */
function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason: Error) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

function renderGamePage() {
  return render(
    <MemoryRouter initialEntries={[`/game/${FINISHED}`]}>
      <Routes>
        <Route path="/game/:gameId" element={<GamePage />} />
        <Route path="/" element={<p>Lobby</p>} />
      </Routes>
    </MemoryRouter>,
  );
}

describe('GamePage while a rematch starts', () => {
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

  it('shows a spinner in place of the no-seat message once the store holds the new lobby', () => {
    useLobbyStore.setState({ gameId: NEW_LOBBY, playerId: 'p3', rematchPendingFor: FINISHED });

    renderGamePage();

    expect(screen.getByText(REMATCH_STARTING_MESSAGE)).toBeInTheDocument();
    expect(screen.getByRole('status', { name: /loading/i })).toBeInTheDocument();
    expect(screen.queryByText(NO_SEAT_TEXT)).not.toBeInTheDocument();
  });

  it('still shows the no-seat message when the store holds no seat at all', () => {
    useLobbyStore.setState({ gameId: null, playerId: null, restoreSeat: () => false });

    renderGamePage();

    expect(screen.getByText(NO_SEAT_TEXT)).toBeInTheDocument();
    expect(screen.queryByText(REMATCH_STARTING_MESSAGE)).not.toBeInTheDocument();
  });

  it('shows the spinner during the offer and the failure on the result screen after it', async () => {
    const user = userEvent.setup();
    const offer = deferred<{ rematchGameId?: string }>();
    const offerRematch = vi.fn((request: { rematchGameId?: string }) =>
      request.rematchGameId === undefined ? Promise.resolve({}) : offer.promise);
    Object.assign(client, {
      getMatch: vi.fn().mockRejectedValue(new Error('no match')),
      offerRematch,
      createGame: vi.fn().mockResolvedValue({ gameId: NEW_LOBBY, playerId: 'p3', playerToken: 'secret' }),
      leaveGame: vi.fn().mockResolvedValue({}),
    } satisfies Partial<Record<keyof MtgApiClient, unknown>>);
    renderGamePage();
    expect(screen.getByText('Game Over')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: /rematch/i }));

    expect(await screen.findByText(REMATCH_STARTING_MESSAGE)).toBeInTheDocument();
    expect(screen.queryByText(NO_SEAT_TEXT)).not.toBeInTheDocument();
    expect(useLobbyStore.getState().gameId).toBe(NEW_LOBBY);

    offer.reject(new Error(OFFER_FAILURE));

    expect(await screen.findByText(`Rematch failed: ${OFFER_FAILURE}`)).toBeInTheDocument();
    expect(screen.getByText('Game Over')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /rematch/i })).toBeEnabled();
    expect(screen.queryByText(REMATCH_STARTING_MESSAGE)).not.toBeInTheDocument();
    expect(useLobbyStore.getState().gameId).toBe(FINISHED);
    expect(client.leaveGame).toHaveBeenCalledWith({ gameId: NEW_LOBBY, playerId: 'p3' });
  });
});
