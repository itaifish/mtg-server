import { describe, expect, it } from 'vitest';
import { listEntry, presetDeckText } from '../presetDecks';

describe('presetDeckText', () => {
  it('writes the main deck, a Sideboard line, then the sideboard', () => {
    const text = presetDeckText({
      main: [['Lightning Bolt', 4], ['Mountain', 20]],
      sideboard: [['Blood Moon', 2]],
    });
    expect(text).toBe('4 Lightning Bolt\n20 Mountain\nSideboard\n2 Blood Moon');
  });
});

describe('listEntry', () => {
  it('reads a name and a count', () => {
    expect(listEntry(['Wear // Tear', 1])).toEqual(['Wear // Tear', 1]);
  });

  it.each([[['Mountain']], [[4, 'Mountain']], [['Mountain', 4, 1]]])('refuses %j', (entry) => {
    expect(() => listEntry(entry)).toThrow('not [name, count]');
  });
});
