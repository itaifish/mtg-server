import { beforeEach, describe, expect, it, vi } from 'vitest';
import {
  cardsMissingFromRegistry,
  loadImplementedCards,
  resetImplementedCardsCache,
} from '../registryCardNames';

describe('loadImplementedCards', () => {
  beforeEach(() => {
    resetImplementedCardsCache();
  });

  it('fetches every page once and shares the result', async () => {
    const listImplementedCards = vi
      .fn()
      .mockResolvedValueOnce({
        cards: [{ name: 'Grizzly Bears', summary: '{1}{G} Creature — Bear 2/2' }],
        totalCount: 2,
        nextOffset: 1,
      })
      .mockResolvedValueOnce({
        cards: [{ name: 'Lightning Bolt', summary: '{R} Instant' }],
        totalCount: 2,
      });

    const first = await loadImplementedCards({ listImplementedCards });
    const second = await loadImplementedCards({ listImplementedCards });

    expect(first.map((card) => card.name)).toEqual(['Grizzly Bears', 'Lightning Bolt']);
    expect(second).toBe(first);
    expect(listImplementedCards).toHaveBeenCalledTimes(2);
    expect(listImplementedCards).toHaveBeenNthCalledWith(1, { limit: 250, offset: 0 });
    expect(listImplementedCards).toHaveBeenNthCalledWith(2, { limit: 250, offset: 1 });
  });

  it('retries the request after a failure', async () => {
    const listImplementedCards = vi
      .fn()
      .mockRejectedValueOnce(new Error('offline'))
      .mockResolvedValueOnce({ cards: [{ name: 'Mountain', summary: 'Basic Land — Mountain' }], totalCount: 1 });

    await expect(loadImplementedCards({ listImplementedCards })).rejects.toThrow('offline');
    await expect(loadImplementedCards({ listImplementedCards })).resolves.toHaveLength(1);
    expect(listImplementedCards).toHaveBeenCalledTimes(2);
  });
});

describe('cardsMissingFromRegistry', () => {
  const known = new Set(['Lightning Bolt', 'Mountain']);

  it('lists the missing names once, in deck order', () => {
    const missing = cardsMissingFromRegistry(
      [
        { cardName: 'Lightning Bolt', count: 4 },
        { cardName: 'Black Lotus', count: 4 },
        { cardName: 'Mountain', count: 20 },
        { cardName: 'Black Lotus', count: 1 },
        { cardName: 'Ancestral Recall', count: 1 },
      ],
      known,
    );

    expect(missing).toEqual(['Black Lotus', 'Ancestral Recall']);
  });

  it('reports nothing for a deck of registered cards', () => {
    expect(cardsMissingFromRegistry([{ cardName: 'Mountain', count: 20 }], known)).toEqual([]);
  });
});