import type { GameLogEntry } from '@/types/api';

/**
 * How many log entries the client keeps for one game. The server sends only
 * its latest 50, and a storm or cascade turn writes more than that, so the
 * client keeps the entries it has seen.
 */
export const EVENT_HISTORY_CAPACITY = 500;

/** The log entries this client has seen in one game, oldest first. */
export interface EventHistory {
  gameId: string;
  entries: GameLogEntry[];
}

/**
 * Adds the entries of a new state to the history of `gameId`. Entries the
 * history already holds are skipped, and the oldest ones leave once the
 * history is over `capacity`. A history of another game is replaced.
 */
export function mergeEventHistory(
  history: EventHistory | null,
  gameId: string,
  incoming: readonly GameLogEntry[],
  capacity: number = EVENT_HISTORY_CAPACITY,
): EventHistory {
  const held = history?.gameId === gameId ? history.entries : [];
  const lastSequence = held.length > 0 ? held[held.length - 1].sequence : -Infinity;
  const added = incoming.filter((entry) => entry.sequence > lastSequence);
  if (history?.gameId === gameId && added.length === 0) return history;
  const entries = [...held, ...added];
  return { gameId, entries: entries.length > capacity ? entries.slice(entries.length - capacity) : entries };
}
