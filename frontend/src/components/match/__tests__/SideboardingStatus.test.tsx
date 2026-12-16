import { describe, expect, it, vi } from 'vitest';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { SideboardingScreen } from '../SideboardingScreen';
import { ALICE, sideboardingMatch, testDeck } from './fixtures';

function renderScreen(match = sideboardingMatch()) {
  const onSubmitDeck = vi.fn();
  const onChoose = vi.fn();
  render(<SideboardingScreen match={match} playerId={ALICE} onSubmitDeck={onSubmitDeck} onChoose={onChoose} />);
  return { onSubmitDeck, onChoose };
}

describe('SideboardingScreen status and scroll', () => {
  it('says who won the last game and what is still missing', () => {
    renderScreen();

    expect(screen.getByText('Bob won game 1. The match stands at Alice 0 - Bob 1.')).toBeInTheDocument();
    expect(screen.getByRole('status')).toHaveTextContent(
      'Game 2 starts after: you submit your deck, Bob submits a deck, you choose play or draw.',
    );
  });

  it('moves the choice above the deck list', () => {
    renderScreen();

    const dialog = screen.getByRole('dialog', { name: 'Sideboarding' });
    const choice = within(dialog).getByRole('group', { name: 'Play or draw' });
    const decks = within(dialog).getByRole('region', { name: 'Main deck' });
    expect(choice.compareDocumentPosition(decks) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it('keeps Submit deck enabled after moving a card each way', async () => {
    const user = userEvent.setup();
    renderScreen();

    await user.click(screen.getByRole('button', { name: 'To sideboard: Lightning Bolt' }));
    await user.click(screen.getByRole('button', { name: 'To main deck: High Noon' }));

    expect(screen.getByRole('button', { name: 'Submit deck' })).toBeEnabled();
    expect(screen.getByRole('heading', { name: 'Main deck (60)' })).toBeInTheDocument();
  });

  it('says the opponent submitted and waits only for their deck to be final', () => {
    renderScreen(sideboardingMatch({
      players: [
        { playerId: ALICE, name: 'Alice', wins: 0, deckSubmitted: true },
        { playerId: 'bob', name: 'Bob', wins: 1, deckSubmitted: false },
      ],
      playOrDraw: 'DRAW',
      yourDeck: testDeck(),
    }));

    expect(screen.getByText('Bob is sideboarding.')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Update deck' })).toBeInTheDocument();
    expect(screen.getByRole('status')).toHaveTextContent('Game 2 starts after: Bob submits a deck.');
  });
});
