import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { CreateGameForm } from '../CreateGameForm';
import { BOT_OPPONENT_TEXT } from '../botOpponent';
import { useLobbyStore } from '@/stores/lobbyStore';
import { storage } from '@/services/storage';

const TEXT = {
  gameNameLabel: 'Game Name',
  decklistLabel: 'Or paste a decklist',
  playerName: 'Test Player',
  trainedDeckIds: ['ruby-storm', 'esper-goryos'],
  burnOption: 'Preset: Burn',
  noDeckOption: 'Choose a deck',
  gameName: 'Against the bot',
  decklist: '4 Lightning Bolt',
} as const;

const getBotOpponent = vi.hoisted(() => vi.fn());

vi.mock('@/api/hooks', () => {
  const client = { getBotOpponent };
  return { useApiClient: () => client };
});

describe('CreateGameForm with the bot deck cleared', () => {
  beforeEach(() => {
    getBotOpponent.mockReset();
    getBotOpponent.mockResolvedValue({ available: true, trainedDeckIds: TEXT.trainedDeckIds });
    vi.spyOn(storage, 'listDecks').mockResolvedValue([]);
    useLobbyStore.setState({ playerName: TEXT.playerName, isCreating: false, error: null });
  });

  afterEach(() => vi.restoreAllMocks());

  it('asks for a bot deck again instead of using the deck picked before', async () => {
    const user = userEvent.setup();
    const createGame = vi.fn();
    useLobbyStore.setState({ createGame });
    render(<CreateGameForm />);
    await user.type(screen.getByLabelText(TEXT.gameNameLabel), TEXT.gameName);
    await user.type(screen.getByLabelText(TEXT.decklistLabel), TEXT.decklist);
    const checkbox = screen.getByLabelText(BOT_OPPONENT_TEXT.checkboxLabel);
    await waitFor(() => expect(checkbox).toBeEnabled());
    await user.click(checkbox);
    const botPicker = screen.getByLabelText(BOT_OPPONENT_TEXT.deckLabel);
    await user.selectOptions(botPicker, TEXT.burnOption);
    await screen.findByText(/cards, \d+ in the sideboard/);

    await user.selectOptions(botPicker, TEXT.noDeckOption);
    await user.click(screen.getByRole('button', { name: BOT_OPPONENT_TEXT.submitLabel }));

    expect(screen.getByRole('alert')).toHaveTextContent(BOT_OPPONENT_TEXT.noBotDeck);
    expect(createGame).not.toHaveBeenCalled();
  });
});
