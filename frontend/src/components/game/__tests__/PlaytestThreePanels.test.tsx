import { describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/react';
import { PhaseIndicator } from '../PhaseIndicator';
import { PlayerPanel } from '../PlayerPanel';
import { GameStatus, GamePhase } from '@/types/enums';
import type { PlayerInfo } from '@/types/models';

const alice: PlayerInfo = {
  playerId: 'p1', name: 'Alice', lifeTotal: 20, ready: true, handSize: 7, librarySize: 53,
  poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0,
};

describe('PhaseIndicator spell count', () => {
  it('shows the spells cast this turn', () => {
    render(<PhaseIndicator currentStatus={GameStatus.IN_PROGRESS} currentPhase={GamePhase.PRECOMBAT_MAIN} spellsCastThisTurn={4} />);

    expect(screen.getByText('Spells this turn: 4')).toHaveAttribute('title', expect.stringContaining('Storm'));
  });

  it('hides the count when it is zero or unknown', () => {
    const { rerender } = render(<PhaseIndicator currentStatus={GameStatus.IN_PROGRESS} spellsCastThisTurn={0} />);
    expect(screen.queryByText(/Spells this turn/)).not.toBeInTheDocument();

    rerender(<PhaseIndicator currentStatus={GameStatus.IN_PROGRESS} />);
    expect(screen.queryByText(/Spells this turn/)).not.toBeInTheDocument();
  });
});

describe('PlayerPanel energy', () => {
  it('hides energy for a player with none', () => {
    render(<PlayerPanel player={alice} isActive={false} />);

    expect(screen.queryByTitle('Energy counters')).not.toBeInTheDocument();
  });

  it('shows energy once the player has some', () => {
    render(<PlayerPanel player={{ ...alice, energy: 3 }} isActive={false} />);

    expect(screen.getByTitle('Energy counters')).toHaveTextContent('Energy 3');
  });
});
