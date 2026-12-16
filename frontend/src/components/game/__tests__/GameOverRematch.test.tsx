import { beforeEach, describe, expect, it, onTestFinished, vi } from 'vitest';
import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter } from 'react-router-dom';
import { REMATCH_SETTLE_MS } from '@/components/lobby/rematch';
import { GameOverOverlay } from '../GameOverOverlay';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameFormat } from '@/types/enums';
import type { MtgApiClient } from '@/api/client';
import type { PlayerInfo } from '@/types/models';

const mockNavigate = vi.fn();
vi.mock('react-router-dom', async () => {
  const actual = await vi.importActual('react-router-dom');
  return { ...actual, useNavigate: () => mockNavigate };
});

const deck = [{ cardName: 'Mountain', count: 20 }];
const players: PlayerInfo[] = [
  { playerId: 'p1', name: 'Alice', lifeTotal: 12, ready: true, handSize: 0, librarySize: 40, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 },
  { playerId: 'p2', name: 'Bob', lifeTotal: 0, ready: true, handSize: 0, librarySize: 40, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0, hasLost: true },
];

function mockClient(): MtgApiClient {
  let offered: string | undefined;
  return {
    createGame: vi.fn().mockResolvedValue({ gameId: 'new-game', playerId: 'p3', playerToken: 'secret' }),
    offerRematch: vi.fn((request: { rematchGameId?: string }) => {
      if (request.rematchGameId !== undefined) offered = request.rematchGameId;
      return Promise.resolve({ rematchGameId: offered });
    }),
    leaveGame: vi.fn().mockResolvedValue({}),
    joinGame: vi.fn().mockResolvedValue({ playerId: 'p4', playerToken: 't' }),
  } as unknown as MtgApiClient;
}

describe('GameOverOverlay rematch', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useLobbyStore.setState({
      gameId: 'game-1',
      playerId: 'p1',
      playerName: 'Alice',
      lastSetup: { format: GameFormat.MODERN, gameName: 'Friday Night', decklist: deck, sideboard: [] },
    });
    sessionStorage.clear();
  });

  it('says whether this player won', () => {
    render(
      <MemoryRouter>
        <GameOverOverlay players={players} client={mockClient()} />
      </MemoryRouter>,
    );

    expect(screen.getByText('Alice wins!')).toBeInTheDocument();
    expect(screen.getByText('You won!')).toBeInTheDocument();
  });

  it('creates a game with the same deck and goes to it', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    onTestFinished(() => {
      vi.useRealTimers();
    });
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    const client = mockClient();
    render(
      <MemoryRouter>
        <GameOverOverlay players={players} client={client} />
      </MemoryRouter>,
    );

    await user.click(screen.getByRole('button', { name: /rematch/i }));
    await act(() => vi.advanceTimersByTimeAsync(REMATCH_SETTLE_MS));

    expect(client.createGame).toHaveBeenCalledWith({
      format: GameFormat.MODERN,
      gameName: 'Friday Night (rematch game-1)',
      playerName: 'Alice',
      decklist: deck,
      sideboard: [],
    });
    await waitFor(() => expect(mockNavigate).toHaveBeenCalledWith('/game/new-game'));
    expect(useLobbyStore.getState().gameId).toBe('new-game');
  });

  it('disables rematch when the deck is not known', () => {
    useLobbyStore.setState({ lastSetup: null });
    render(
      <MemoryRouter>
        <GameOverOverlay players={players} client={mockClient()} />
      </MemoryRouter>,
    );

    expect(screen.getByRole('button', { name: /rematch/i })).toBeDisabled();
    expect(screen.getByRole('button', { name: /back to lobby/i })).toBeEnabled();
  });
});
