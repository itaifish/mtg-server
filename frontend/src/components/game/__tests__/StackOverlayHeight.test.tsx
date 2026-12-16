import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import { STACK_PANEL_MAX_HEIGHT, StackOverlay } from '../StackOverlay';
import { useGameStore } from '@/stores/gameStore';
import { GameStatus } from '@/types/enums';
import type { GetGameStateResponse, StackEntryInfo } from '@/types/api';

vi.mock('@/hooks/useCardImage', () => ({
  useCardImage: () => null,
}));

/** A storm turn puts Grapeshot and its four copies on the stack. */
const STORM_STACK_SIZE = 5;

const grapeshots: StackEntryInfo[] = Array.from({ length: STORM_STACK_SIZE }, (_, index) => ({
  name: 'Grapeshot',
  controller: 'p1',
  objectId: index + 1,
  targets: [{ player: { playerId: 'p2' } }],
}));

const gameState: GetGameStateResponse = {
  gameId: 'g1',
  status: GameStatus.IN_PROGRESS,
  players: [
    { playerId: 'p1', name: 'Alice', lifeTotal: 20, ready: true, handSize: 3, librarySize: 50, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 },
    { playerId: 'p2', name: 'Bob', lifeTotal: 20, ready: true, handSize: 7, librarySize: 51, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 },
  ],
  turnNumber: 5,
  actionCount: 0,
  stack: grapeshots,
};

describe('StackOverlay height', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    useGameStore.setState({ gameState });
  });

  it('keeps a tall stack inside the table and scrolls it, so it never covers the buttons below', () => {
    render(<StackOverlay />);

    const panel = screen.getByRole('region', { name: 'Stack' });
    expect(panel.style.maxHeight).toBe(STACK_PANEL_MAX_HEIGHT);
    expect(panel.style.overflowY).toBe('auto');
    expect(screen.getAllByText('Targets: Bob')).toHaveLength(STORM_STACK_SIZE);
  });
});
