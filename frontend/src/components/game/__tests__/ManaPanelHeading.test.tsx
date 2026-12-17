import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import { ManaPanel } from '../ManaPanel';
import { useGameStore } from '@/stores/gameStore';
import { LegalActionType } from '@/types/enums';
import { headingLevels, skippedHeadingLevels } from '@/test/headingOutline';

vi.mock('@/hooks/useGameActions', () => ({ useGameActions: () => ({ activateManaAbility: vi.fn(), isLoading: false }) }));
vi.mock('@/api/hooks', () => {
  const client = {};
  return { useApiClient: () => client };
});

const GAME_PAGE_LEVEL = 1;

describe('ManaPanel heading (WCAG 1.3.1)', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
  });

  it('sits one level under the game page heading', () => {
    useGameStore.setState({ legalActions: [{ actionType: LegalActionType.ACTIVATE_MANA_ABILITY, objectId: 12 }] });
    const { container } = render(<ManaPanel />);

    expect(screen.getByRole('heading', { name: 'Mana Abilities', level: GAME_PAGE_LEVEL + 1 })).toBeInTheDocument();
    expect(skippedHeadingLevels(headingLevels(container), GAME_PAGE_LEVEL)).toEqual([]);
  });
});
