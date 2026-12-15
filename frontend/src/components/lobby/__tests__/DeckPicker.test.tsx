import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { DeckPicker } from '../DeckPicker';
import { storage } from '@/services/storage';

const SAVED_DECK_NAME = 'Burn';
const SAVED_DECK_TEXT = '4 Lightning Bolt\n16 Mountain';

describe('DeckPicker', () => {
  beforeEach(() => {
    vi.spyOn(storage, 'listDecks').mockResolvedValue([SAVED_DECK_NAME]);
    vi.spyOn(storage, 'loadDeck').mockResolvedValue(SAVED_DECK_TEXT);
  });

  afterEach(() => vi.restoreAllMocks());

  it('offers both preset decks without a trip to the deck builder', async () => {
    const onSelect = vi.fn();
    render(<DeckPicker onSelect={onSelect} />);

    await userEvent.selectOptions(screen.getByLabelText('Deck'), 'Preset: Eldrazi Tron (Jumba)');

    await waitFor(() => expect(onSelect).toHaveBeenCalled());
    const [main, sideboard] = onSelect.mock.calls[0];
    expect(main.length).toBeGreaterThan(0);
    expect(sideboard.length).toBeGreaterThan(0);
    expect(screen.getByText('60 cards, 15 in the sideboard')).toBeInTheDocument();
  });

  it('loads a saved deck from storage', async () => {
    const onSelect = vi.fn();
    render(<DeckPicker onSelect={onSelect} />);

    await screen.findByRole('option', { name: `Saved: ${SAVED_DECK_NAME}` });
    await userEvent.selectOptions(screen.getByLabelText('Deck'), `Saved: ${SAVED_DECK_NAME}`);

    await waitFor(() => expect(storage.loadDeck).toHaveBeenCalledWith(SAVED_DECK_NAME));
    expect(screen.getByText('20 cards, 0 in the sideboard')).toBeInTheDocument();
  });
});
