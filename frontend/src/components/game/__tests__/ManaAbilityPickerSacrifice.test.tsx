import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { ManaAbilityPicker } from '../ManaAbilityPicker';
import { useGameStore } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction } from '@/types/models';
import {
  FOOD_A, FOOD_B, GOOSE_A, GOOSE_MANA_INDEX, TAP, goose, permanent, pool,
} from '@/utils/__tests__/gooseFoodFixtures';
import { LegalActionType } from '@/types/enums';

const mockActivateManaAbility = vi.fn();

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({ activateManaAbility: mockActivateManaAbility, isLoading: false }),
}));

const TAP_FOR_COLORLESS: LegalAction = {
  actionType: LegalActionType.ACTIVATE_MANA_ABILITY,
  objectId: GOOSE_A,
  abilityIndex: 0,
  manaProduced: pool({ colorless: 1 }),
  costs: [TAP],
};

function openPicker(foods: number[]) {
  useGameStore.setState({
    gameState: {
      battlefield: [
        permanent(GOOSE_A, 'Gilded Goose', ['Creature']),
        ...foods.map((food) => permanent(food, 'Food', ['Artifact'])),
      ],
    } as unknown as GetGameStateResponse,
  });
  useUiStore.getState().setManaAbilityPicker({ objectId: GOOSE_A, abilities: [TAP_FOR_COLORLESS, goose(GOOSE_A, foods)] });
}

describe('ManaAbilityPicker sacrifice costs', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useGameStore.getState().reset();
    useUiStore.getState().reset();
  });

  it('shows each ability with its costs and names the one Food', async () => {
    const user = userEvent.setup();
    openPicker([FOOD_A]);
    render(<ManaAbilityPicker />);

    expect(screen.getByRole('button', { name: '{C} {T}' })).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: '{G} {T}, Sacrifice Food' }));

    expect(mockActivateManaAbility).toHaveBeenCalledWith(GOOSE_A, GOOSE_MANA_INDEX, FOOD_A);
    expect(useUiStore.getState().manaAbilityPicker).toBeNull();
  });

  it('asks which Food with two and sends the chosen one', async () => {
    const user = userEvent.setup();
    openPicker([FOOD_A, FOOD_B]);
    render(<ManaAbilityPicker />);

    await user.click(screen.getByRole('button', { name: '{G} {T}, Sacrifice a Food' }));
    expect(screen.getByRole('group', { name: 'Sacrifice which permanent for Gilded Goose?' })).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: `Sacrifice Food #${FOOD_B}` }));

    expect(mockActivateManaAbility).toHaveBeenCalledWith(GOOSE_A, GOOSE_MANA_INDEX, FOOD_B);
    expect(useUiStore.getState().manaAbilityPicker).toBeNull();
  });

  it('goes back to the abilities on Escape and keeps the picker open', async () => {
    const user = userEvent.setup();
    openPicker([FOOD_A, FOOD_B]);
    render(<ManaAbilityPicker />);

    await user.click(screen.getByRole('button', { name: '{G} {T}, Sacrifice a Food' }));
    await user.keyboard('{Escape}');

    expect(useUiStore.getState().manaAbilityPicker).not.toBeNull();
    expect(await screen.findByRole('button', { name: '{G} {T}, Sacrifice a Food' })).toHaveFocus();
    expect(mockActivateManaAbility).not.toHaveBeenCalled();
  });
});
