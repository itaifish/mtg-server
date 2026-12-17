import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { ManaPanel } from '../ManaPanel';
import { useGameStore } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';
import type { GetGameStateResponse } from '@/types/api';
import { axe } from '@/test/axe';
import { FOOD_A, FOOD_B, GOOSE_A, goose, permanent } from '@/utils/__tests__/gooseFoodFixtures';

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({ activateManaAbility: vi.fn(), isLoading: false }),
}));

describe('mana sacrifice choice', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    useUiStore.getState().reset();
  });

  it('has no serious or critical violations while asking which Food', async () => {
    const user = userEvent.setup();
    useGameStore.setState({
      gameState: {
        battlefield: [
          permanent(GOOSE_A, 'Gilded Goose', ['Creature']),
          permanent(FOOD_A, 'Food', ['Artifact']),
          permanent(FOOD_B, 'Food', ['Artifact'], true),
        ],
      } as unknown as GetGameStateResponse,
      legalActions: [goose(GOOSE_A, [FOOD_A, FOOD_B])],
    });
    const { baseElement } = render(<main><ManaPanel /></main>);
    await user.click(screen.getByRole('button', { name: /Gilded Goose/ }));

    expect(screen.getByRole('button', { name: `Sacrifice Food #${FOOD_B}, tapped` })).toHaveFocus();
    expect(await axe(baseElement)).toHaveNoViolations();
  });
});
