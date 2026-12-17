import type { GameLogEntry } from '@/types/api';

const TURN_LINE = /^Turn (\d+), .+: (.+)$/;
/** The steps a turn's log opens with. The first turn has no untap step. */
const TURN_OPENING_STEPS: ReadonlySet<string> = new Set(['untap step', 'upkeep step']);
const CAST_VERB = ' cast ';

function turnOf(entry: GameLogEntry): { turn: number; step: string } | undefined {
  const match = entry.text.match(TURN_LINE);
  return match ? { turn: Number(match[1]), step: match[2] } : undefined;
}

function isContiguous(entries: readonly GameLogEntry[]): boolean {
  return entries.every((entry, index) => index === 0 || entry.sequence === entries[index - 1].sequence + 1);
}

/**
 * CR 702.40a: storm counts the spells cast before it this turn, by every
 * player. The count comes from the "<player> cast <card>" lines of the log
 * since the turn began. `undefined` when the log the client holds does not
 * reach back to the start of the turn or has a gap, because the count could
 * then be too low.
 */
export function spellsCastThisTurn(
  entries: readonly GameLogEntry[],
  playerNames: readonly string[],
): number | undefined {
  const lastTurnLine = [...entries].reverse().map(turnOf).find((line) => line !== undefined);
  if (!lastTurnLine) return undefined;
  const { turn } = lastTurnLine;
  const start = entries.findIndex((entry) => turnOf(entry)?.turn === turn);
  if (!TURN_OPENING_STEPS.has(turnOf(entries[start])!.step)) return undefined;
  const thisTurn = entries.slice(start);
  if (!isContiguous(thisTurn)) return undefined;
  const casts = playerNames.map((name) => `${name}${CAST_VERB}`);
  return thisTurn.filter((entry) => casts.some((prefix) => entry.text.startsWith(prefix))).length;
}
