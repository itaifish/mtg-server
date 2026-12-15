import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { DeckBuilderPage } from '../DeckBuilderPage';

const api = vi.hoisted(() => ({
  listImplementedCards: vi.fn(async () => ({ cards: [], totalCount: 0 })),
  getCard: vi.fn(),
}));

vi.mock('@/api/hooks', () => ({ useApiClient: () => api }));

vi.mock('@/services/storage', () => ({
  storage: {
    saveDeck: vi.fn(),
    loadDeck: vi.fn(async () => null),
    listDecks: vi.fn(async () => []),
    deleteDeck: vi.fn(),
    saveSettings: vi.fn(),
    loadSettings: vi.fn(async () => null),
  },
}));

const PROBLEMS_LABEL = /modern deck problems/i;

describe('DeckBuilderPage Modern validation', () => {
  beforeEach(() => {
    localStorage.clear();
  });

  it('shows nothing for an empty editor', () => {
    render(<DeckBuilderPage />);

    expect(screen.queryByLabelText(PROBLEMS_LABEL)).not.toBeInTheDocument();
  });

  it('names the card and the rule it breaks', () => {
    localStorage.setItem('mtg-decklist', '55 Mountain\n5 Lightning Bolt');
    render(<DeckBuilderPage />);

    const problems = screen.getByLabelText(PROBLEMS_LABEL);
    expect(problems).toHaveTextContent('Lightning Bolt: a Modern deck can have at most 4 copies');
  });

  it('names a banned card', () => {
    localStorage.setItem('mtg-decklist', '59 Mountain\n1 Simian Spirit Guide');
    render(<DeckBuilderPage />);

    expect(screen.getByLabelText(PROBLEMS_LABEL)).toHaveTextContent('Simian Spirit Guide is banned in Modern');
  });

  it.each(['boros-energy', 'eldrazi-tron'])('shows no problems for the %s preset', async (presetId) => {
    const user = userEvent.setup();
    render(<DeckBuilderPage />);

    await user.selectOptions(screen.getByLabelText(/preset decks/i), presetId);

    expect(screen.queryByLabelText(PROBLEMS_LABEL)).not.toBeInTheDocument();
  });
});
