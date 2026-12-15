import { act } from 'react';
import { render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { GameClockInfo } from '@/types/api';
import type { PlayerInfo } from '@/types/models';
import {
  CLOCK_TICK_MS,
  LOW_TIME_WARNING_MS,
  formatClock,
  isLowTime,
  GameClock,
  PlayerClock,
} from '../ChessClock';

const ONE_SECOND_MS = 1000;
const TEN_MINUTES_MS = 600_000;
const NINE_SECONDS_MS = 9_000;

function player(playerId: string, name: string): PlayerInfo {
  return {
    playerId,
    name,
    lifeTotal: 20,
    ready: true,
    handSize: 7,
    librarySize: 53,
    poisonCounters: 0,
    mulliganCount: 0,
    hasKept: false,
    energy: 0,
  };
}

const players = [player('p1', 'Alice'), player('p2', 'Bob')];

function clock(overrides: Partial<GameClockInfo> = {}): GameClockInfo {
  return {
    players: [
      { playerId: 'p1', remainingMillis: TEN_MINUTES_MS },
      { playerId: 'p2', remainingMillis: TEN_MINUTES_MS },
    ],
    ...overrides,
  };
}

describe('formatClock', () => {
  it('formats minutes and seconds', () => {
    expect(formatClock(TEN_MINUTES_MS)).toBe('10:00');
    expect(formatClock(NINE_SECONDS_MS)).toBe('0:09');
    expect(formatClock(0)).toBe('0:00');
  });

  it('rounds up and never goes below zero', () => {
    expect(formatClock(TEN_MINUTES_MS - 1)).toBe('10:00');
    expect(formatClock(-1)).toBe('0:00');
  });
});

describe('isLowTime', () => {
  it('warns at and below one minute, but not at zero', () => {
    expect(isLowTime(LOW_TIME_WARNING_MS)).toBe(true);
    expect(isLowTime(LOW_TIME_WARNING_MS + 1)).toBe(false);
    expect(isLowTime(0)).toBe(false);
  });
});

describe('PlayerClock', () => {
  it('shows the name and the time', () => {
    render(
      <PlayerClock name="Alice" remainingMillis={TEN_MINUTES_MS} running={false} timedOut={false} />,
    );

    expect(screen.getByRole('timer', { name: 'Alice time remaining 10:00' })).toBeInTheDocument();
  });

  it('marks a low clock as a warning', () => {
    render(
      <PlayerClock name="Alice" remainingMillis={LOW_TIME_WARNING_MS} running timedOut={false} />,
    );

    expect(screen.getByRole('timer')).toHaveAttribute('data-low-time', 'true');
  });

  it('says when a player is out of time', () => {
    render(<PlayerClock name="Bob" remainingMillis={0} running={false} timedOut />);

    expect(screen.getByRole('timer')).toHaveTextContent('out of time');
  });
});

describe('GameClock', () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it('counts the running player down between polls', () => {
    render(
      <GameClock
        clock={clock({
          players: [
            { playerId: 'p1', remainingMillis: TEN_MINUTES_MS },
            { playerId: 'p2', remainingMillis: NINE_SECONDS_MS },
          ],
          runningPlayerId: 'p2',
        })}
        players={players}
      />,
    );

    expect(screen.getByRole('timer', { name: 'Bob time remaining 0:09' })).toBeInTheDocument();
    expect(screen.getByRole('timer', { name: 'Alice time remaining 10:00' })).toBeInTheDocument();

    act(() => {
      vi.advanceTimersByTime(CLOCK_TICK_MS * 4);
    });

    expect(screen.getByRole('timer', { name: 'Bob time remaining 0:08' })).toBeInTheDocument();
    expect(screen.getByRole('timer', { name: 'Alice time remaining 10:00' })).toBeInTheDocument();
  });

  it('uses the fresh time from the next poll', () => {
    const { rerender } = render(
      <GameClock
        clock={clock({
          players: [{ playerId: 'p1', remainingMillis: TEN_MINUTES_MS }],
          runningPlayerId: 'p1',
        })}
        players={players}
      />,
    );
    act(() => {
      vi.advanceTimersByTime(ONE_SECOND_MS);
    });

    rerender(
      <GameClock
        clock={clock({
          players: [{ playerId: 'p1', remainingMillis: TEN_MINUTES_MS - 2 * ONE_SECOND_MS }],
          runningPlayerId: 'p1',
        })}
        players={players}
      />,
    );

    expect(screen.getByRole('timer', { name: 'Alice time remaining 9:58' })).toBeInTheDocument();
  });

  it('renders no clock for a game that has no time bank', () => {
    render(<GameClock clock={clock({ players: [] })} players={[]} />);

    expect(screen.queryByRole('timer')).toBeNull();
  });
});
