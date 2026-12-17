import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { StackOverlay } from '../StackOverlay';
import { useGameStore } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';
import { IN_GAME } from './gameA11yFixtures';

vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => undefined }));

const GIANT_GROWTH = 51;

describe('a stack entry from the keyboard (WCAG 2.1.1, 2.5.3)', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useGameStore.setState({ gameState: IN_GAME });
  });

  it('is a button named by the text on it, and Enter opens the card', async () => {
    const user = userEvent.setup();
    render(<StackOverlay />);

    const entry = screen.getByRole('button', { name: 'Giant Growth Spell · Bob' });
    await user.tab();
    await user.tab();
    expect(entry).toHaveFocus();
    await user.keyboard('{Enter}');

    expect(useUiStore.getState().selectedObjectId).toBe(GIANT_GROWTH);
  });

  it('keeps the arrow of the header out of its name', () => {
    render(<StackOverlay />);
    expect(screen.getByRole('button', { name: 'Stack (1)' })).toHaveAttribute('aria-expanded', 'true');
  });
});
