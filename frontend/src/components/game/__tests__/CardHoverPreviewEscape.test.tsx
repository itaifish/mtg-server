import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, fireEvent, render, screen } from '@testing-library/react';
import { CardHoverPreview } from '../CardPreview';
import { useGameStore } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';
import { BEARS, IN_GAME } from './gameA11yFixtures';

vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => undefined }));
vi.mock('../useCardOracle', () => ({ useCardOracle: () => ({ data: undefined, loading: false }) }));

const HOVER_DELAY_MS = 250;

describe('the hover card (WCAG 1.4.13)', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useGameStore.setState({ gameState: IN_GAME });
  });
  afterEach(() => vi.useRealTimers());

  it('goes away on Escape while the pointer stays on the card', () => {
    useUiStore.setState({ hoveredObjectId: BEARS });
    render(<CardHoverPreview />);
    act(() => vi.advanceTimersByTime(HOVER_DELAY_MS));
    expect(screen.getAllByText('Grizzly Bears').length).toBeGreaterThan(0);

    fireEvent.keyDown(window, { key: 'Escape' });

    expect(screen.queryByText('Grizzly Bears')).not.toBeInTheDocument();
    expect(useUiStore.getState().hoveredObjectId).toBe(BEARS);
  });
});
