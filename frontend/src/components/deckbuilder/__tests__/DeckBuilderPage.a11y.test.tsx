import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { DeckBuilderPage } from '../DeckBuilderPage';
import { axe } from '@/test/axe';

const api = vi.hoisted(() => ({
  listImplementedCards: vi.fn(async () => ({ cards: [], totalCount: 0 })),
  getCard: vi.fn(),
}));

vi.mock('@/api/hooks', () => ({ useApiClient: () => api }));

const decks = new Map<string, string>([['Burn', '4 Lightning Bolt\n20 Mountain']]);

vi.mock('@/services/storage', () => ({
  storage: {
    saveDeck: vi.fn(async (name: string, content: string) => { decks.set(name, content); }),
    loadDeck: vi.fn(async (name: string) => decks.get(name) ?? null),
    listDecks: vi.fn(async () => [...decks.keys()].sort()),
    deleteDeck: vi.fn(async (name: string) => { decks.delete(name); }),
    saveSettings: vi.fn(),
    loadSettings: vi.fn(async () => null),
  },
}));

describe('DeckBuilderPage accessibility', () => {
  beforeEach(() => {
    localStorage.clear();
  });

  it('has no serious or critical violations with a saved deck and a decklist with a problem', async () => {
    const { container } = render(<DeckBuilderPage />);
    await screen.findByText('Burn');
    await userEvent.type(screen.getByPlaceholderText(/lightning bolt/i), '5 Lightning Bolt\nnot a card line');
    expect(await axe(container)).toHaveNoViolations();
  });
});
