import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { DecisionDialog } from './DecisionDialog';
import { useGameStore } from '@/stores/gameStore';
import type { PendingDecisionInfo } from '@/types/api';
import { IN_GAME, ME } from '../__tests__/gameA11yFixtures';

const answerDecision = vi.fn();
vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({ answerDecision }),
}));
vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => null }));
vi.mock('@/components/game/useCardOracle', () => ({ useCardOracle: () => ({ data: undefined, loading: false }) }));

function yesNo(prompt: string): PendingDecisionInfo {
  return { playerId: ME, prompt, decision: { yesNo: {} } };
}

describe('DecisionDialog context', () => {
  beforeEach(() => {
    answerDecision.mockReset();
    useGameStore.setState({ gameState: IN_GAME, resolvingSource: null });
  });

  it('names the ability that asks, with its text', () => {
    useGameStore.setState({
      resolvingSource: {
        name: 'Simic Growth Chamber ability',
        controller: ME,
        abilityText: "When this land enters, return a land you control to its owner's hand.",
      },
    });
    render(<DecisionDialog pending={yesNo('Choose a permanent you control')} playerId={ME} />);

    const dialog = screen.getByRole('dialog', { name: 'Game decision' });
    expect(dialog).toHaveTextContent("From Simic Growth Chamber ability: When this land enters, return a land you control to its owner's hand.");
  });

  it('says what the answers of a surveil do and still answers yes', async () => {
    render(<DecisionDialog pending={yesNo('Put Generous Ent into your graveyard?')} playerId={ME} />);

    const dialog = screen.getByRole('dialog', { name: 'Game decision' });
    expect(within(dialog).getByRole('button', { name: 'No, keep on top' })).toBeInTheDocument();
    await userEvent.click(within(dialog).getByRole('button', { name: 'Yes, graveyard' }));
    expect(answerDecision).toHaveBeenCalledWith({ yesNo: { value: true } });
  });

  it('keeps plain Yes and No when the prompt says enough', () => {
    render(<DecisionDialog pending={yesNo('Sacrifice a creature for casualty?')} playerId={ME} />);

    expect(screen.getByRole('button', { name: 'Yes' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'No' })).toBeInTheDocument();
  });

  it('shows an activated ability with its effect in words', () => {
    useGameStore.setState({
      resolvingSource: { name: 'Oliphaunt ability', controller: ME, abilityText: '{1}, Discard this card: SearchLibrary' },
    });
    render(<DecisionDialog pending={yesNo('Search your library')} playerId={ME} />);

    expect(screen.getByRole('dialog', { name: 'Game decision' })).toHaveTextContent('From Oliphaunt ability: {1}, Discard this card: Search library');
  });
});
