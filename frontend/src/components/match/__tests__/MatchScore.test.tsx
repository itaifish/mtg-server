import { describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/react';
import { MatchStatus } from '@/types/enums';
import { MATCH_DRAWN_LABEL, MatchScore } from '../MatchScore';
import { BOB, sideboardingMatch } from './fixtures';

describe('MatchScore', () => {
  it('shows the length, the wins and the game number', () => {
    render(<MatchScore match={sideboardingMatch()} />);

    const score = screen.getByRole('status', { name: 'Match score' });
    expect(score).toHaveTextContent('Best of three');
    expect(score).toHaveTextContent('Alice 0 - Bob 1');
    expect(score).toHaveTextContent('Game 1');
  });

  it('names the winner of a finished match', () => {
    render(<MatchScore match={sideboardingMatch({ status: MatchStatus.FINISHED, winnerId: BOB })} />);

    expect(screen.getByText('Bob wins the match')).toBeInTheDocument();
  });

  it('shows a drawn match', () => {
    render(<MatchScore match={sideboardingMatch({ status: MatchStatus.FINISHED })} />);

    expect(screen.getByText(MATCH_DRAWN_LABEL)).toBeInTheDocument();
  });
});
