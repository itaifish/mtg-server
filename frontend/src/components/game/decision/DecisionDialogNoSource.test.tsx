import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import { DecisionDialog } from './DecisionDialog';
import { useGameStore } from '@/stores/gameStore';
import type { PendingDecisionInfo } from '@/types/api';
import { IN_GAME, ME } from '../__tests__/gameA11yFixtures';

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({ answerDecision: vi.fn() }),
}));
vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => null }));
vi.mock('@/components/game/useCardOracle', () => ({ useCardOracle: () => ({ data: undefined, loading: false }) }));

const PITCH_PROMPT = 'Exile a blue card from your hand rather than pay the mana cost?';
const OPPONENT_SPELL = IN_GAME.stack![0].name;

function pitchChoice(sourceName?: string): PendingDecisionInfo {
  return { playerId: ME, prompt: PITCH_PROMPT, decision: { yesNo: {} }, sourceName };
}

describe('DecisionDialog source while another spell is on the stack', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    useGameStore.setState({ gameState: { ...IN_GAME, pendingDecision: pitchChoice() } });
  });

  it('shows no source when the server names none, and does not guess the top of the stack', () => {
    render(<DecisionDialog pending={pitchChoice()} playerId={ME} />);

    const dialog = screen.getByRole('dialog', { name: 'Game decision' });
    expect(dialog).toHaveTextContent(PITCH_PROMPT);
    expect(dialog).not.toHaveTextContent('From');
    expect(dialog).not.toHaveTextContent(OPPONENT_SPELL);
  });

  it('names the card being cast, not the spell it responds to', () => {
    render(<DecisionDialog pending={pitchChoice('Force of Will')} playerId={ME} />);

    const dialog = screen.getByRole('dialog', { name: 'Game decision' });
    expect(dialog).toHaveTextContent('From Force of Will');
    expect(dialog).not.toHaveTextContent(OPPONENT_SPELL);
  });
});
