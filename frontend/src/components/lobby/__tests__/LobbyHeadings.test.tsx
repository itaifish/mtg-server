import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import { LobbyPage } from '../LobbyPage';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useGameStore } from '@/stores/gameStore';
import { GameStatus } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import { headingLevels, skippedHeadingLevels } from '@/test/headingOutline';

vi.mock('@/api/hooks', () => {
  const client = {};
  return { useApiClient: () => client };
});

const PAGE_LEVEL = 1;
const SECTION_LEVEL = 2;
const LOBBY_SECTIONS = ['Resume game', 'Create Game', 'Available Games'];

function renderLobby() {
  return render(<MemoryRouter><LobbyPage /></MemoryRouter>);
}

describe('lobby headings (WCAG 1.3.1)', () => {
  beforeEach(() => {
    useLobbyStore.getState().reset();
    useGameStore.getState().reset();
    useGameStore.setState({ fetchGameState: vi.fn() });
    useLobbyStore.setState({ fetchGames: vi.fn() });
  });

  it('puts every lobby section one level under the page heading', () => {
    const { container } = renderLobby();

    expect(skippedHeadingLevels(headingLevels(container))).toEqual([]);
    for (const name of LOBBY_SECTIONS) {
      expect(screen.getByRole('heading', { name, level: SECTION_LEVEL })).toBeInTheDocument();
    }
  });

  it('gives the waiting room a page heading', () => {
    useLobbyStore.setState({ gameId: 'g1', playerId: 'p1' });
    useGameStore.setState({
      gameState: { gameId: 'g1', status: GameStatus.WAITING_FOR_PLAYERS, players: [], turnNumber: 0, actionCount: 0 } as GetGameStateResponse,
    });
    const { container } = renderLobby();

    expect(screen.getByRole('heading', { name: 'Waiting Room', level: PAGE_LEVEL })).toBeInTheDocument();
    expect(skippedHeadingLevels(headingLevels(container))).toEqual([]);
  });
});
