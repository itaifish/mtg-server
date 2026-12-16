import { describe, expect, it, vi } from 'vitest';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { PlayOrDraw } from '@/types/enums';
import { SideboardingScreen } from '../SideboardingScreen';
import { ALICE, BOB, sideboardingMatch, testDeck } from './fixtures';

function renderScreen(playerId = ALICE, match = sideboardingMatch()) {
  const onSubmitDeck = vi.fn();
  const onChoose = vi.fn();
  render(<SideboardingScreen match={match} playerId={playerId} onSubmitDeck={onSubmitDeck} onChoose={onChoose} />);
  return { onSubmitDeck, onChoose };
}

describe('SideboardingScreen', () => {
  it('shows the main deck and sideboard with their card counts', () => {
    renderScreen();

    expect(screen.getByRole('heading', { name: 'Main deck (60)' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'Sideboard (3)' })).toBeInTheDocument();
  });

  it('swaps cards and submits the new deck', async () => {
    const user = userEvent.setup();
    const { onSubmitDeck } = renderScreen();

    await user.click(screen.getByRole('button', { name: 'To sideboard: Lightning Bolt' }));
    await user.click(screen.getByRole('button', { name: 'To main deck: High Noon' }));
    await user.click(screen.getByRole('button', { name: 'Submit deck' }));

    expect(onSubmitDeck).toHaveBeenCalledWith({
      decklist: [
        { cardName: 'Lightning Bolt', count: 3 },
        { cardName: 'Mountain', count: 56 },
        { cardName: 'High Noon', count: 1 },
      ],
      sideboard: [
        { cardName: 'High Noon', count: 2 },
        { cardName: 'Lightning Bolt', count: 1 },
      ],
    });
  });

  it('blocks a deck under 60 cards and says why', async () => {
    const user = userEvent.setup();
    const { onSubmitDeck } = renderScreen();

    await user.click(screen.getByRole('button', { name: 'To sideboard: Mountain' }));

    expect(screen.getByRole('alert')).toHaveTextContent('at least 60 cards and has 59');
    expect(screen.getByRole('button', { name: 'Submit deck' })).toBeDisabled();
    expect(onSubmitDeck).not.toHaveBeenCalled();
  });

  it('lets the loser of the last game choose play or draw', async () => {
    const user = userEvent.setup();
    const { onChoose } = renderScreen(ALICE);

    await user.click(within(screen.getByRole('group', { name: 'Play or draw' })).getByRole('button', { name: 'Draw first' }));

    expect(onChoose).toHaveBeenCalledWith(PlayOrDraw.DRAW);
  });

  it('shows the winner who chooses instead of choice buttons', () => {
    renderScreen(BOB, sideboardingMatch({ yourDeck: testDeck() }));

    expect(screen.queryByRole('group', { name: 'Play or draw' })).not.toBeInTheDocument();
    expect(screen.getByText('Alice chooses play or draw.')).toBeInTheDocument();
  });

  it('shows the choice once it is made', () => {
    renderScreen(BOB, sideboardingMatch({ playOrDraw: PlayOrDraw.PLAY }));

    expect(screen.getByText('Alice chose to play first.')).toBeInTheDocument();
  });

  it('says when the opponent has submitted a deck', () => {
    const match = sideboardingMatch();
    match.players[1].deckSubmitted = true;
    renderScreen(ALICE, match);

    expect(screen.getByText('Bob is ready.')).toBeInTheDocument();
  });
});
