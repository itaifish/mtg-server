import { describe, expect, it } from 'vitest';
import { mergeEventHistory } from '../eventHistory';

const entry = (sequence: number) => ({ sequence, text: `line ${sequence}` });
const range = (from: number, to: number) => Array.from({ length: to - from + 1 }, (_, index) => entry(from + index));

describe('mergeEventHistory', () => {
  it('keeps entries that left the server window', () => {
    const first = mergeEventHistory(null, 'g1', range(1, 50));
    const second = mergeEventHistory(first, 'g1', range(31, 80));

    expect(second.entries.map((e) => e.sequence)).toEqual(range(1, 80).map((e) => e.sequence));
  });

  it('returns the same history when nothing is new', () => {
    const first = mergeEventHistory(null, 'g1', range(1, 5));

    expect(mergeEventHistory(first, 'g1', range(1, 5))).toBe(first);
  });

  it('starts over for another game', () => {
    const first = mergeEventHistory(null, 'g1', range(1, 5));

    expect(mergeEventHistory(first, 'g2', range(1, 2))).toEqual({ gameId: 'g2', entries: range(1, 2) });
  });

  it('drops the oldest entries beyond the capacity', () => {
    const history = mergeEventHistory(null, 'g1', range(1, 10), 4);

    expect(history.entries.map((e) => e.sequence)).toEqual([7, 8, 9, 10]);
  });
});
