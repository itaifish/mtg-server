import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameStatus } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import { UNLISTED_REMATCH_HINT, WaitingRoom, waitingRoomHint } from '../WaitingRoom';

vi.mock('@/api/hooks', () => {
  const client = {};
  return { useApiClient: () => client };
});

const LOBBY = 'rematch-lobby';
const ME = 'p1';
const FINISHED = 'finished-game';

function player(playerId: string) {
  return { playerId, name: playerId, lifeTotal: 20, ready: false, handSize: 0, librarySize: 0, poisonCounters: 0, mulliganCount: 0, hasKept: false, energy: 0 };
}

function lobbyWith(playerIds: string[]): GetGameStateResponse {
  return { gameId: LOBBY, status: GameStatus.WAITING_FOR_PLAYERS, players: playerIds.map(player), turnNumber: 0, actionCount: 0 };
}

function renderRoom() {
  return render(<MemoryRouter><WaitingRoom /></MemoryRouter>);
}

describe('waitingRoomHint in an unlisted lobby', () => {
  it('says the lobby is not in the lobby list and points at the invite link', () => {
    const hint = waitingRoomHint(lobbyWith([ME]), ME, true);

    expect(hint).toBe(UNLISTED_REMATCH_HINT);
    expect(hint).toMatch(/not in the lobby list/i);
    expect(hint).toMatch(/invite link/i);
    expect(hint).not.toMatch(/join this game from the lobby list/i);
  });

  it('asks for Ready as in any lobby once both seats are taken', () => {
    expect(waitingRoomHint(lobbyWith([ME, 'p2']), ME, true)).toMatch(/press "i am ready"/i);
  });
});

describe('WaitingRoom in a rematch lobby', () => {
  beforeEach(() => {
    useLobbyStore.getState().reset();
    useGameStore.getState().reset();
    useGameStore.setState({ gameState: lobbyWith([ME]), fetchGameState: vi.fn() });
    useLobbyStore.setState({ gameId: LOBBY, playerId: ME });
  });

  it('tells a player waiting alone that the lobby is unlisted', () => {
    useLobbyStore.setState({
      rematchContext: { gameId: FINISHED, finishedGameId: FINISHED, finishedPlayerId: 'old-p1', lobbyGameId: LOBBY },
    });

    renderRoom();

    expect(screen.getByText(UNLISTED_REMATCH_HINT)).toBeInTheDocument();
  });

  it('keeps the lobby list hint in a lobby that is listed', () => {
    renderRoom();

    expect(screen.getByText(/join this game from the lobby list/i)).toBeInTheDocument();
    expect(screen.queryByText(UNLISTED_REMATCH_HINT)).not.toBeInTheDocument();
  });
});
