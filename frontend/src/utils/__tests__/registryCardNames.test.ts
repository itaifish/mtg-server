import { describe, expect, it } from 'vitest';
import { cardsMissingFromRegistry, REGISTRY_CARD_NAMES } from '../registryCardNames';

describe('card registry check', () => {
  it('knows the cards the server registers', () => {
    expect(REGISTRY_CARD_NAMES.has('Lightning Bolt')).toBe(true);
    expect(REGISTRY_CARD_NAMES.has('Grizzly Bears')).toBe(true);
  });

  it('lists the missing names once, in deck order', () => {
    const missing = cardsMissingFromRegistry([
      { cardName: 'Lightning Bolt', count: 4 },
      { cardName: 'Black Lotus', count: 4 },
      { cardName: 'Mountain', count: 20 },
      { cardName: 'Black Lotus', count: 1 },
      { cardName: 'Ancestral Recall', count: 1 },
    ]);

    expect(missing).toEqual(['Black Lotus', 'Ancestral Recall']);
  });

  it('reports nothing for a deck of registered cards', () => {
    expect(cardsMissingFromRegistry([{ cardName: 'Mountain', count: 20 }])).toEqual([]);
  });
});
