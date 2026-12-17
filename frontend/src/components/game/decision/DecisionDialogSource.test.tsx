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

function yesNo(prompt: string, sourceName?: string): PendingDecisionInfo {
  return { playerId: ME, prompt, decision: { yesNo: {} }, sourceName };
}

describe('DecisionDialog context', () => {
  beforeEach(() => {
    answerDecision.mockReset();
    useGameStore.setState({ gameState: IN_GAME });
  });

  it('names the card the server says is asking', () => {
    render(<DecisionDialog pending={yesNo('Choose a permanent you control', 'Simic Growth Chamber')} playerId={ME} />);

    expect(screen.getByRole('dialog', { name: 'Game decision' })).toHaveTextContent('From Simic Growth Chamber');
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
});
