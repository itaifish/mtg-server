import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter } from 'react-router-dom';
import type { MtgApiClient } from '@/api/client';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameFormat, GameStatus, MatchLength, MatchStatus } from '@/types/enums';
import type { PlayerInfo } from '@/types/models';
import { MATCH_CONTINUES_MESSAGE, RematchButton } from '../RematchButton';

const mockNavigate = vi.fn();
vi.mock('react-router-dom', async () => {
  const actual = await vi.importActual('react-router-dom');
  return { ...actual, useNavigate: () => mockNavigate };
});

const DECK = [{ cardName: 'Mountain', count: 20 }];
const PLAYERS = [
  { playerId: 'p1', name: 'Alice' },
  { playerId: 'p2', name: 'Bob' },
] as PlayerInfo[];

function renderButton(client: MtgApiClient) {
  return render(<MemoryRouter><RematchButton client={client} players={PLAYERS} /></MemoryRouter>);
}

describe('RematchButton', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    sessionStorage.clear();
    useLobbyStore.getState().reset();
    useLobbyStore.setState({
      gameId: 'game-1',
      playerId: 'p2',
      playerName: 'Bob',
      lastSetup: { format: GameFormat.MODERN, gameName: 'Friday Night', decklist: DECK, sideboard: [] },
    });
  });

  it('joins the rematch the opponent opened in one click and goes to it', async () => {
    const user = userEvent.setup();
    const client = {
      getMatch: vi.fn().mockRejectedValue(new Error('no match')),
      listGames: vi.fn().mockResolvedValue({
        games: [{ gameId: 'opened', name: 'Friday Night (rematch game-1)', format: GameFormat.MODERN, playerCount: 1, status: GameStatus.WAITING_FOR_PLAYERS }],
      }),
      getGameState: vi.fn().mockResolvedValue({ players: [{ playerId: 'h', name: 'Alice' }] }),
      joinGame: vi.fn().mockResolvedValue({ playerId: 'p9', playerToken: 't' }),
    } as unknown as MtgApiClient;
    renderButton(client);

    await user.click(screen.getByRole('button', { name: /rematch/i }));

    expect(client.getGameState).toHaveBeenCalledWith({ gameId: 'opened' });
    expect(mockNavigate).toHaveBeenCalledWith('/game/opened');
    expect(useLobbyStore.getState().gameId).toBe('opened');
  });

  it('explains that a running match moves on to its next game', async () => {
    const user = userEvent.setup();
    const client = {
      getMatch: vi.fn().mockResolvedValue({ match: { status: MatchStatus.SIDEBOARDING, length: MatchLength.BEST_OF_THREE } }),
    } as unknown as MtgApiClient;
    renderButton(client);

    await user.click(screen.getByRole('button', { name: /rematch/i }));

    expect(await screen.findByText(MATCH_CONTINUES_MESSAGE)).toBeInTheDocument();
    expect(mockNavigate).not.toHaveBeenCalled();
    expect(screen.getByRole('button', { name: /rematch/i })).toBeEnabled();
  });
});
