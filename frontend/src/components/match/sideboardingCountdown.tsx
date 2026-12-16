import { useEffect, useState } from 'react';

export const COUNTDOWN_TICK_MS = 1000;
const SECONDS_PER_MINUTE = 60;
const MINUTES_DIGITS = 2;

/** Whole seconds until `deadline`, never below zero. */
export function remainingSeconds(deadline: string, now: number): number {
  const end = Date.parse(deadline);
  if (Number.isNaN(end)) return 0;
  return Math.max(0, Math.ceil((end - now) / 1000));
}

export function formatRemaining(seconds: number): string {
  const minutes = Math.floor(seconds / SECONDS_PER_MINUTE);
  const rest = seconds % SECONDS_PER_MINUTE;
  return `${String(minutes).padStart(MINUTES_DIGITS, '0')}:${String(rest).padStart(2, '0')}`;
}

/** Counts the sideboarding limit down and stops at zero. */
export function SideboardingCountdown({ deadline }: { deadline: string }) {
  const [remaining, setRemaining] = useState(() => remainingSeconds(deadline, Date.now()));

  useEffect(() => {
    const tick = () => setRemaining(remainingSeconds(deadline, Date.now()));
    tick();
    const id = window.setInterval(tick, COUNTDOWN_TICK_MS);
    return () => window.clearInterval(id);
  }, [deadline]);

  return (
    <span role="timer" aria-live="off">
      {remaining > 0
        ? `Sideboarding time left: ${formatRemaining(remaining)}`
        : 'Sideboarding time ran out.'}
    </span>
  );
}