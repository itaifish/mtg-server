import { beforeEach, describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/react';
import { WaitingForOpponent } from '../WaitingForOpponent';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameStatus } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';

const players = [
  { playerId: 'p1', name: 'Alice', lifeTotal: 20, ready: true, handSize: 7, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 },
  { playerId: 'p2', name: 'Bob', lifeTotal: 20, ready: true, handSize: 7, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 },
];

function state(priorityPlayerId?: string): GetGameStateResponse {
  return {
    gameId: 'g1',
    status: GameStatus.IN_PROGRESS,
    players,
    turnNumber: 1,
    actionCount: 0,
    priorityPlayerId,
  };
}

describe('WaitingForOpponent', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    useLobbyStore.setState({ playerId: 'p1' });
  });

  it('announces the wait to screen readers without covering the phase strip', () => {
    useGameStore.setState({ gameState: state('p2') });
    render(<WaitingForOpponent />);
    const status = screen.getByRole('status');
    expect(status).toHaveTextContent('Waiting for Bob. They have priority.');
    expect(status).toHaveClass('sr-only');
  });

  it('keeps an empty status in the page while the player has priority', () => {
    useGameStore.setState({ gameState: state('p1') });
    render(<WaitingForOpponent />);
    expect(screen.getByRole('status')).toBeEmptyDOMElement();
  });
});