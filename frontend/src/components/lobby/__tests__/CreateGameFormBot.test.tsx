import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { CreateGameForm } from '../CreateGameForm';
import { BOT_OPPONENT_TEXT } from '../botOpponent';
import { CREATE_GAME_TEXT } from '../createGameText';
import { useLobbyStore } from '@/stores/lobbyStore';
import { storage } from '@/services/storage';
import { MatchLength, TimeBank } from '@/types/enums';

const TRAINED_DECK_IDS = ['ruby-storm', 'esper-goryos'];
const NO_MODEL_REASON = 'This server has no trained bot model.';
const STORM_OPTION = `Preset: Ruby Storm${BOT_OPPONENT_TEXT.trainedSuffix}`;
const GORYOS_OPTION = `Preset: Esper Goryo's${BOT_OPPONENT_TEXT.trainedSuffix}`;
const UNTRAINED_OPTION = 'Preset: Burn';

const getBotOpponent = vi.hoisted(() => vi.fn());

vi.mock('@/api/hooks', () => {
  const client = { getBotOpponent };
  return { useApiClient: () => client };
});

function offerBot() {
  getBotOpponent.mockResolvedValue({ available: true, trainedDeckIds: TRAINED_DECK_IDS });
}

async function checkPlayVsBot(user: ReturnType<typeof userEvent.setup>) {
  const checkbox = screen.getByLabelText(BOT_OPPONENT_TEXT.checkboxLabel);
  await waitFor(() => expect(checkbox).toBeEnabled());
  await user.click(checkbox);
}

describe('CreateGameForm against the bot', () => {
  beforeEach(() => {
    getBotOpponent.mockReset();
    vi.spyOn(storage, 'listDecks').mockResolvedValue([]);
    useLobbyStore.setState({ playerName: 'Test Player', isCreating: false, error: null });
  });

  afterEach(() => vi.restoreAllMocks());

  it('turns the option off and says why when the server has no model', async () => {
    getBotOpponent.mockResolvedValue({ available: false, unavailableReason: NO_MODEL_REASON, trainedDeckIds: TRAINED_DECK_IDS });
    render(<CreateGameForm />);

    const checkbox = screen.getByLabelText(BOT_OPPONENT_TEXT.checkboxLabel);
    expect(await screen.findByText(NO_MODEL_REASON)).toBeInTheDocument();
    expect(checkbox).toBeDisabled();
    expect(checkbox).not.toBeChecked();
    expect(checkbox).toHaveAccessibleDescription(NO_MODEL_REASON);
    expect(screen.queryByLabelText(BOT_OPPONENT_TEXT.deckLabel)).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: CREATE_GAME_TEXT.submitLabel })).toBeInTheDocument();
  });

  it('turns the option off when the server does not answer', async () => {
    getBotOpponent.mockRejectedValue(new Error('network down'));
    render(<CreateGameForm />);

    expect(await screen.findByText(BOT_OPPONENT_TEXT.unreachable)).toBeInTheDocument();
    expect(screen.getByLabelText(BOT_OPPONENT_TEXT.checkboxLabel)).toBeDisabled();
  });

  it('keeps the option off while the server has not answered', () => {
    getBotOpponent.mockReturnValue(new Promise(() => {}));
    render(<CreateGameForm />);

    expect(screen.getByText(BOT_OPPONENT_TEXT.checking)).toBeInTheDocument();
    expect(screen.getByLabelText(BOT_OPPONENT_TEXT.checkboxLabel)).toBeDisabled();
  });

  it('says which decks the bot was trained on and marks them in both deck pickers', async () => {
    offerBot();
    const user = userEvent.setup();
    render(<CreateGameForm />);

    expect(await screen.findByText(/trained only on games between Ruby Storm and Esper Goryo's/)).toBeInTheDocument();
    expect(screen.queryByRole('option', { name: STORM_OPTION })).not.toBeInTheDocument();
    await checkPlayVsBot(user);

    for (const label of ['Deck', BOT_OPPONENT_TEXT.deckLabel]) {
      const picker = screen.getByLabelText(label);
      const options = Array.from(picker.querySelectorAll('option')).map((option) => option.textContent);
      expect(options).toContain(STORM_OPTION);
      expect(options).toContain(GORYOS_OPTION);
      expect(options).toContain(UNTRAINED_OPTION);
    }
  });

  it('asks for the bot deck before it creates the game', async () => {
    offerBot();
    const user = userEvent.setup();
    const createGame = vi.fn();
    useLobbyStore.setState({ createGame });
    render(<CreateGameForm />);
    await user.type(screen.getByLabelText('Game Name'), 'Against the bot');
    await user.type(screen.getByLabelText('Or paste a decklist'), '4 Lightning Bolt');
    await checkPlayVsBot(user);
    await user.click(screen.getByRole('button', { name: BOT_OPPONENT_TEXT.submitLabel }));

    expect(screen.getByRole('alert')).toHaveTextContent(BOT_OPPONENT_TEXT.noBotDeck);
    expect(createGame).not.toHaveBeenCalled();
  });

  it('creates a game against the bot with the deck picked for it', async () => {
    offerBot();
    const user = userEvent.setup();
    const createGame = vi.fn();
    useLobbyStore.setState({ createGame });
    render(<CreateGameForm />);
    await user.type(screen.getByLabelText('Game Name'), 'Against the bot');
    await user.type(screen.getByLabelText('Or paste a decklist'), '4 Lightning Bolt');
    await user.selectOptions(screen.getByLabelText('Time bank'), TimeBank.TEN_MINUTES);
    await user.selectOptions(screen.getByLabelText('Match'), MatchLength.BEST_OF_THREE);
    await checkPlayVsBot(user);
    await user.selectOptions(screen.getByLabelText(BOT_OPPONENT_TEXT.deckLabel), UNTRAINED_OPTION);
    await screen.findAllByText(/cards, \d+ in the sideboard/);
    await user.click(screen.getByRole('button', { name: BOT_OPPONENT_TEXT.submitLabel }));

    expect(createGame).toHaveBeenCalledTimes(1);
    const [, format, gameName, playerName, decklist, sideboard, timeBank, matchLength, botOpponent] = createGame.mock.calls[0];
    expect([format, gameName, playerName]).toEqual(['MODERN', 'Against the bot', 'Test Player']);
    expect(decklist).toEqual([{ count: 4, cardName: 'Lightning Bolt' }]);
    expect(sideboard).toEqual([]);
    expect(timeBank).toBe(TimeBank.TEN_MINUTES);
    expect(matchLength).toBe(MatchLength.BEST_OF_THREE);
    expect(botOpponent.decklist.length).toBeGreaterThan(0);
    expect(botOpponent.sideboard.length).toBeGreaterThan(0);
  });

  it('creates a game between people once the option is cleared again', async () => {
    offerBot();
    const user = userEvent.setup();
    const createGame = vi.fn();
    useLobbyStore.setState({ createGame });
    render(<CreateGameForm />);
    await user.type(screen.getByLabelText('Game Name'), 'With a friend');
    await user.type(screen.getByLabelText('Or paste a decklist'), '4 Lightning Bolt');
    await checkPlayVsBot(user);
    await user.click(screen.getByLabelText(BOT_OPPONENT_TEXT.checkboxLabel));
    await user.click(screen.getByRole('button', { name: CREATE_GAME_TEXT.submitLabel }));

    expect(createGame).toHaveBeenCalledWith(
      expect.anything(),
      'MODERN',
      'With a friend',
      'Test Player',
      [{ count: 4, cardName: 'Lightning Bolt' }],
      [],
    );
  });
});
