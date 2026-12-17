import { describe, expect, it } from 'vitest';
import { spellsCastThisTurn } from '../spellsCastThisTurn';

const PLAYERS = ['Alice', 'Bob'];

function log(...texts: string[]) {
  return texts.map((text, index) => ({ sequence: index + 1, text }));
}

describe('spellsCastThisTurn', () => {
  it('counts the spells of every player since the turn began', () => {
    const entries = log(
      'Turn 2, Bob: cleanup step',
      'Bob cast Thoughtseize targeting Alice',
      'Turn 3, Alice: untap step',
      'Turn 3, Alice: upkeep step',
      'Turn 3, Alice: precombat main phase',
      'Alice cast Desperate Ritual',
      'Bob cast Force of Negation targeting Desperate Ritual',
      'Alice cast Manamorphose',
      'Alice drew a card',
    );

    expect(spellsCastThisTurn(entries, PLAYERS)).toBe(3);
  });

  it('counts the first turn, which opens with its upkeep', () => {
    expect(spellsCastThisTurn(log('Turn 1, Alice: upkeep step', 'Alice cast Amulet of Vigor'), PLAYERS)).toBe(1);
  });

  it('is unknown when the start of the turn is no longer in the log', () => {
    const entries = log('Turn 5, Alice: precombat main phase', 'Alice cast Pyretic Ritual');

    expect(spellsCastThisTurn(entries, PLAYERS)).toBeUndefined();
  });

  it('is unknown when the log has a gap this turn', () => {
    const entries = [
      { sequence: 1, text: 'Turn 5, Alice: untap step' },
      { sequence: 9, text: 'Alice cast Pyretic Ritual' },
    ];

    expect(spellsCastThisTurn(entries, PLAYERS)).toBeUndefined();
  });

  it('does not count a card that only has cast in its name', () => {
    const entries = log('Turn 4, Bob: untap step', 'Outcast Rider entered the battlefield');

    expect(spellsCastThisTurn(entries, PLAYERS)).toBe(0);
  });

  it('is unknown before the game has a turn', () => {
    expect(spellsCastThisTurn(log('Alice drew a card (x7)'), PLAYERS)).toBeUndefined();
  });
});
