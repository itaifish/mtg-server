import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter } from 'react-router-dom';
import { LobbyPage } from '../LobbyPage';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useGameStore } from '@/stores/gameStore';
import { GameStatus } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { GameSummary } from '@/stores/lobbyStore';
import { axe } from '@/test/axe';

vi.mock('@/api/hooks', () => {
  const client = {};
  return { useApiClient: () => client };
});

const OPEN_GAME = { gameId: 'g2', name: 'Friday game', status: GameStatus.WAITING_FOR_PLAYERS, playerCount: 1, format: 'MODERN' } as unknown as GameSummary;

function renderLobby() {
  return render(<MemoryRouter><LobbyPage /></MemoryRouter>);
}

describe('LobbyPage accessibility', () => {
  beforeEach(() => {
    useLobbyStore.getState().reset();
    useGameStore.getState().reset();
    useGameStore.setState({ fetchGameState: vi.fn() });
    useLobbyStore.setState({ fetchGames: vi.fn() });
  });

  it('has no serious or critical violations with the create form and a game to join', async () => {
    useLobbyStore.setState({ games: [OPEN_GAME] });
    const { container } = renderLobby();
    expect(await axe(container)).toHaveNoViolations();
  });

  it('has no serious or critical violations with the join dialog open', async () => {
    useLobbyStore.setState({ games: [OPEN_GAME] });
    const { baseElement } = renderLobby();
    await userEvent.click(screen.getByRole('button', { name: /join/i }));
    expect(screen.getByRole('dialog')).toBeInTheDocument();
    expect(await axe(baseElement)).toHaveNoViolations();
  });

  it('has no serious or critical violations in the waiting room', async () => {
    useLobbyStore.setState({ gameId: 'g1', playerId: 'p1' });
    useGameStore.setState({
      gameState: {
        gameId: 'g1', status: GameStatus.WAITING_FOR_PLAYERS,
        players: [{ playerId: 'p1', name: 'Alice', lifeTotal: 20, ready: false, handSize: 7, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: false, energy: 0 }],
        turnNumber: 0, actionCount: 0,
      } as GetGameStateResponse,
    });
    const { container } = renderLobby();
    expect(await axe(container)).toHaveNoViolations();
  });
});
