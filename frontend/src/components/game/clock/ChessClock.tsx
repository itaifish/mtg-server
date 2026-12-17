import { useEffect, useState } from 'react';
import type { GameClockInfo } from '@/types/api';
import type { PlayerInfo } from '@/types/models';

/** At or below this the clock is shown as a warning. */
export const LOW_TIME_WARNING_MS = 60_000;
/** How often a running clock redraws between server polls. */
export const CLOCK_TICK_MS = 250;
const MILLIS_PER_SECOND = 1000;
const SECONDS_PER_MINUTE = 60;

export function isLowTime(remainingMillis: number): boolean {
  return remainingMillis > 0 && remainingMillis <= LOW_TIME_WARNING_MS;
}

/** `m:ss`, rounded up so a clock never shows a second less than the server has. */
export function formatClock(remainingMillis: number): string {
  const totalSeconds = Math.ceil(Math.max(0, remainingMillis) / MILLIS_PER_SECOND);
  const minutes = Math.floor(totalSeconds / SECONDS_PER_MINUTE);
  const seconds = totalSeconds % SECONDS_PER_MINUTE;
  return `${minutes}:${String(seconds).padStart(2, '0')}`;
}

export interface PlayerClockProps {
  name: string;
  remainingMillis: number;
  running: boolean;
  timedOut: boolean;
}

const RUNNING_MARK = '▶';

export function PlayerClock({ name, remainingMillis, running, timedOut }: PlayerClockProps) {
  const low = isLowTime(remainingMillis);
  return (
    <span
      role="timer"
      aria-label={`${name} time remaining ${formatClock(remainingMillis)}`}
      title={running ? 'Clock running' : 'Clock stopped'}
      data-low-time={low ? 'true' : undefined}
      data-running={running ? 'true' : undefined}
      style={{
        display: 'inline-flex',
        alignItems: 'center',
        gap: '6px',
        padding: '2px 8px',
        borderRadius: 'var(--radius)',
        border: running
          ? '1px solid var(--color-gold)'
          : 'var(--border-width) var(--border-style) var(--color-border)',
        color: low || timedOut ? 'var(--color-danger-text, var(--color-danger))' : 'var(--color-text)',
        fontWeight: low || timedOut ? 700 : 400,
        fontVariantNumeric: 'tabular-nums',
      }}
    >
      {running && <span aria-hidden="true">{RUNNING_MARK}</span>}
      <span>{name}</span>
      <span>{formatClock(remainingMillis)}</span>
      {timedOut && <span>out of time</span>}
    </span>
  );
}

export interface GameClockProps {
  clock: GameClockInfo;
  players: PlayerInfo[];
}

/** Both clocks, counting the running player down between server polls. */
export function GameClock({ clock, players }: GameClockProps) {
  const [receivedAt, setReceivedAt] = useState(() => Date.now());
  const [, redraw] = useState(0);

  useEffect(() => {
    setReceivedAt(Date.now());
  }, [clock]);

  const runningId = clock.runningPlayerId;
  useEffect(() => {
    if (!runningId) return;
    const id = window.setInterval(() => redraw((tick) => tick + 1), CLOCK_TICK_MS);
    return () => window.clearInterval(id);
  }, [runningId, clock]);

  const elapsed = Date.now() - receivedAt;
  return (
    <div role="group" style={{ display: 'flex', gap: '8px', flexWrap: 'wrap' }} aria-label="Game clocks">
      {clock.players.map((entry) => {
        const running = entry.playerId === runningId;
        const remainingMillis = running
          ? Math.max(0, entry.remainingMillis - elapsed)
          : entry.remainingMillis;
        const player = players.find((candidate) => candidate.playerId === entry.playerId);
        return (
          <PlayerClock
            key={entry.playerId}
            name={player?.name ?? entry.playerId}
            remainingMillis={remainingMillis}
            running={running}
            timedOut={clock.timedOutPlayerId === entry.playerId}
          />
        );
      })}
    </div>
  );
}
