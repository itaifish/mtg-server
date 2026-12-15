import { describe, it, expect } from 'vitest';
import { render, screen } from '@testing-library/react';
import { PhaseIndicator } from '../PhaseIndicator';
import { GameStatus, GamePhase } from '@/types/enums';
import type { PlayerInfo } from '@/types/models';

const players: PlayerInfo[] = [
  { playerId: 'p1', name: 'Alice', lifeTotal: 20, ready: true, handSize: 7, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: false, energy: 0 },
  { playerId: 'p2', name: 'Bob', lifeTotal: 20, ready: true, handSize: 7, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: false, energy: 0 },
];

describe('PhaseIndicator', () => {
  it('renders pregame label when not in progress', () => {
    render(<PhaseIndicator currentStatus={GameStatus.MULLIGAN} />);
    expect(screen.getByText('Mulligan')).toBeInTheDocument();
    expect(screen.getByRole('status', { name: /game status: mulligan/i })).toBeInTheDocument();
  });

  it('renders every phase and marks the current one', () => {
    render(<PhaseIndicator currentStatus={GameStatus.IN_PROGRESS} currentPhase={GamePhase.PRECOMBAT_MAIN} />);
    expect(screen.getByText('Main 1')).toBeInTheDocument();
    expect(screen.getByText('Main 2')).toBeInTheDocument();
    expect(screen.getByText('Attackers')).toBeInTheDocument();
    expect(screen.getByText('Main 1')).toHaveAttribute('aria-current', 'step');
  });

  it('shows whose turn it is and who has priority', () => {
    render(
      <PhaseIndicator
        currentStatus={GameStatus.IN_PROGRESS}
        currentPhase={GamePhase.PRECOMBAT_MAIN}
        players={players}
        playerId="p1"
        activePlayerId="p2"
        priorityPlayerId="p2"
        turnNumber={4}
      />,
    );
    expect(screen.getByText("Bob's turn")).toBeInTheDocument();
    expect(screen.getByText('Waiting for Bob')).toBeInTheDocument();
    expect(screen.getByText('Turn 4')).toBeInTheDocument();
  });

  it('shows lands played this turn', () => {
    render(<PhaseIndicator currentStatus={GameStatus.IN_PROGRESS} currentPhase={GamePhase.PRECOMBAT_MAIN} landsPlayedThisTurn={1} />);
    expect(screen.getByTitle('Lands played this turn')).toHaveTextContent('Lands played: 1 of 1');
  });
});