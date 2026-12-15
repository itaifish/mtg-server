import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { DeckBuilderPage } from '../DeckBuilderPage';
import { PRESET_DECKS } from '@/utils/presetDecks';
import { parseDeckText } from '@/utils/decklist';

const api = vi.hoisted(() => ({
  listImplementedCards: vi.fn(),
  getCard: vi.fn(),
}));

vi.mock('@/api/hooks', () => ({ useApiClient: () => api }));

const PRESET_CARD_NAMES = [
  ...new Set(
    PRESET_DECKS.flatMap((deck) => {
      const parsed = parseDeckText(deck.text);
      return [...parsed.main, ...parsed.sideboard].map((entry) => entry.cardName);
    }),
  ),
].sort();

api.listImplementedCards.mockImplementation(
  async (req?: { limit?: number; offset?: number }) => {
    const { limit = 250, offset = 0 } = req ?? {};
    const cards = PRESET_CARD_NAMES.slice(offset, offset + limit).map((name) => ({
      name,
      summary: '',
    }));
    return {
      cards,
      totalCount: PRESET_CARD_NAMES.length,
      nextOffset: offset + limit < PRESET_CARD_NAMES.length ? offset + limit : undefined,
    };
  },
);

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

describe('DeckBuilderPage presets', () => {
  beforeEach(() => {
    localStorage.clear();
  });

  it('loads Boros Energy into the editor', async () => {
    const user = userEvent.setup();
    render(<DeckBuilderPage />);

    await user.selectOptions(screen.getByLabelText(/preset decks/i), 'boros-energy');

    const editor = screen.getByPlaceholderText(/lightning bolt/i) as HTMLTextAreaElement;
    expect(editor.value).toContain('4 Ajani, Nacatl Pariah');
    expect(screen.getByLabelText(/deck name/i)).toHaveValue('Boros Energy (caquaa)');
    expect(screen.getByText('Main deck: 60 · Sideboard: 15')).toBeInTheDocument();
  });

  it('loads Eldrazi Tron into the editor', async () => {
    const user = userEvent.setup();
    render(<DeckBuilderPage />);

    await user.selectOptions(screen.getByLabelText(/preset decks/i), 'eldrazi-tron');

    const editor = screen.getByPlaceholderText(/lightning bolt/i) as HTMLTextAreaElement;
    expect(editor.value).toContain("4 Urza's Tower");
  });

  it('warns about cards the server cannot play', async () => {
    const user = userEvent.setup();
    render(<DeckBuilderPage />);

    await user.type(screen.getByPlaceholderText(/lightning bolt/i), '4 Black Lotus');

    const warning = screen.getByRole('alert');
    expect(warning).toHaveTextContent('The server cannot play these cards yet');
    expect(warning).toHaveTextContent('Black Lotus');
  });

  it.each(['boros-energy', 'eldrazi-tron'])('does not warn for the %s preset', async (presetId) => {
    const user = userEvent.setup();
    render(<DeckBuilderPage />);

    await user.selectOptions(screen.getByLabelText(/preset decks/i), presetId);

    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });

  it('does not warn for a deck of registered cards', async () => {
    const user = userEvent.setup();
    render(<DeckBuilderPage />);

    await user.type(screen.getByPlaceholderText(/lightning bolt/i), '4 Lightning Bolt');

    expect(screen.queryByText(/cannot play these cards/)).not.toBeInTheDocument();
  });
});
