import { describe, expect, it } from 'vitest';
import { groupGameLog } from '../gameLogGroups';

describe('groupGameLog', () => {
  it('folds repeated lines into one with a count', () => {
    const groups = groupGameLog([
      { sequence: 0, text: 'Alice drew a card' },
      { sequence: 1, text: 'Alice drew a card' },
      { sequence: 2, text: 'Bob drew a card' },
    ]);
    expect(groups.map(({ text, count }) => [text, count])).toEqual([['Alice drew a card', 2], ['Bob drew a card', 1]]);
  });

  it('marks the lines that start a step', () => {
    const [step, play] = groupGameLog([
      { sequence: 0, text: 'Turn 2, Bob: precombat main phase' },
      { sequence: 1, text: "Bob played Urza's Mine" },
    ]);
    expect(step.isStepStart).toBe(true);
    expect(play.isStepStart).toBe(false);
  });
});
