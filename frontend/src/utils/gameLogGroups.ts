import type { GameLogEntry } from '@/types/api';

export interface GameLogGroup {
  /** The sequence of the first entry in the group. */
  sequence: number;
  /**
   * The sequence of the last entry in the group. It stays the same when old
   * entries leave the front of the log and changes when the line repeats, so a
   * list keyed on it adds a new row only for a new event.
   */
  lastSequence: number;
  text: string;
  count: number;
  /** True for the "Turn 3, Alice: draw step" lines the server writes at each new step. */
  isStepStart: boolean;
}

const STEP_START = /^Turn \d+, .+: .+(step|phase)$/;

/** Folds runs of the same line into one, so seven draws read as one line. */
export function groupGameLog(entries: readonly GameLogEntry[]): GameLogGroup[] {
  const groups: GameLogGroup[] = [];
  for (const entry of entries) {
    const last = groups[groups.length - 1];
    if (last && last.text === entry.text) {
      last.count += 1;
      last.lastSequence = entry.sequence;
      continue;
    }
    groups.push({ sequence: entry.sequence, lastSequence: entry.sequence, text: entry.text, count: 1, isStepStart: STEP_START.test(entry.text) });
  }
  return groups;
}
