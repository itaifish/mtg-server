import { render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ActionBar, PASS_TURN_BLOCKED } from '../ActionBar';
import { useGameStore } from '@/stores/gameStore';
import { GameStatus, LegalActionType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction } from '@/types/models';

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({ passPriority: vi.fn(), concede: vi.fn(), setAutoPass: vi.fn(), isLoading: false }),
}));

const PASS = [{ actionType: LegalActionType.PASS_PRIORITY }] as LegalAction[];

function renderBar() {
  render(
    <ActionBar legalActions={PASS} isMyTurn isSubmitting={false} onAction={vi.fn()} gameStatus={GameStatus.IN_PROGRESS} />,
  );
  return screen.getByRole('button', { name: 'Pass Turn' });
}

describe('ActionBar Pass Turn', () => {
  beforeEach(() => useGameStore.getState().reset());

  it('is available with an empty stack', () => {
    useGameStore.setState({ gameState: { stack: [] } as unknown as GetGameStateResponse });
    expect(renderBar()).toBeEnabled();
  });

  it('says why it is off while a spell waits to resolve', () => {
    useGameStore.setState({ gameState: { stack: [{ name: 'Chalice of the Void', controller: 'bob' }] } as unknown as GetGameStateResponse });
    const button = renderBar();
    expect(button).toBeDisabled();
    expect(button).toHaveAttribute('title', PASS_TURN_BLOCKED);
  });
});
