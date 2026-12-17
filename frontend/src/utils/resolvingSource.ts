import type { GetGameStateResponse, StackEntryInfo } from '@/types/api';

/**
 * The spell or ability that asks the pending decision. The prompt alone often
 * does not say: "Choose a permanent you control" could come from any card.
 * A spell stays on top of the stack while it is cast and while it resolves,
 * so it is the top of the stack. A triggered or activated ability leaves the
 * stack before it asks, so it is the top of the stack that left since the
 * previous state, and it stays while the same resolution asks more
 * questions. It is `null` when nothing is pending, when something new went on
 * an empty stack, or when the client never saw the source.
 */
export function nextResolvingSource(
  previous: GetGameStateResponse | null,
  next: GetGameStateResponse,
  held: StackEntryInfo | null,
): StackEntryInfo | null {
  if (!next.pendingDecision) return null;
  const after = next.stack ?? [];
  if (!previous || previous.gameId !== next.gameId) return after[after.length - 1] ?? null;
  const before = previous.stack ?? [];
  if (after.length < before.length) return before[before.length - 1];
  if (after.length > 0) return after[after.length - 1];
  return previous.pendingDecision ? held : null;
}
