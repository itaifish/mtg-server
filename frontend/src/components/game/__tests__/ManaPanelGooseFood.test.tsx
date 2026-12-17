import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { ManaPanel } from '../ManaPanel';
import { useGameStore } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';
import type { GetGameStateResponse } from '@/types/api';
import { GamePhase, GameStatus } from '@/types/enums';
import {
  FOOD_A, FOOD_B, GOOSE_A, GOOSE_MANA_INDEX, PLAYER, goose, permanent,
} from '@/utils/__tests__/gooseFoodFixtures';

const mockActivateManaAbility = vi.fn();

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({ activateManaAbility: mockActivateManaAbility, isLoading: false }),
}));

const GOOSE = permanent(GOOSE_A, 'Gilded Goose', ['Creature']);
const FOOD_ONE = permanent(FOOD_A, 'Food', ['Artifact']);
const FOOD_TWO = permanent(FOOD_B, 'Food', ['Artifact']);

function inGame(battlefield = [GOOSE, FOOD_ONE, FOOD_TWO]): GetGameStateResponse {
  return {
    gameId: 'g1',
    status: GameStatus.IN_PROGRESS,
    players: [],
    turnNumber: 2,
    actionCount: 3,
    activePlayerId: PLAYER,
    priorityPlayerId: PLAYER,
    phase: GamePhase.PRECOMBAT_MAIN,
    battlefield,
    stack: [],
  } as unknown as GetGameStateResponse;
}

describe('ManaPanel with Gilded Goose and Food', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useGameStore.getState().reset();
    useUiStore.getState().reset();
  });

  it('says which Food the button sacrifices when there is one', async () => {
    const user = userEvent.setup();
    useGameStore.setState({ gameState: inGame([GOOSE, FOOD_ONE]), legalActions: [goose(GOOSE_A, [FOOD_A])] });
    render(<ManaPanel />);

    const button = screen.getByRole('button', { name: 'Gilded Goose {G} {T}, Sacrifice Food' });
    expect(button).toHaveTextContent('Sacrifice Food');
    await user.click(button);

    expect(mockActivateManaAbility).toHaveBeenCalledWith(GOOSE_A, GOOSE_MANA_INDEX, FOOD_A);
    expect(screen.queryByRole('group')).not.toBeInTheDocument();
  });

  it('asks which Food to sacrifice when there are two and sends the chosen one', async () => {
    const user = userEvent.setup();
    useGameStore.setState({ gameState: inGame(), legalActions: [goose(GOOSE_A, [FOOD_A, FOOD_B])] });
    render(<ManaPanel />);

    const button = screen.getByRole('button', { name: 'Gilded Goose {G} {T}, Sacrifice a Food' });
    expect(button).toHaveAttribute('aria-expanded', 'false');
    await user.click(button);

    expect(mockActivateManaAbility).not.toHaveBeenCalled();
    expect(button).toHaveAttribute('aria-expanded', 'true');
    const choice = screen.getByRole('group', { name: 'Sacrifice which permanent for Gilded Goose?' });
    expect(choice).toBeInTheDocument();
    expect(screen.getByRole('button', { name: `Sacrifice Food #${FOOD_A}` })).toHaveFocus();

    await user.click(screen.getByRole('button', { name: `Sacrifice Food #${FOOD_B}` }));
    expect(mockActivateManaAbility).toHaveBeenCalledWith(GOOSE_A, GOOSE_MANA_INDEX, FOOD_B);
    expect(screen.queryByRole('group')).not.toBeInTheDocument();
  });

  it('picks a Food with the keyboard and closes the choice with Escape', async () => {
    const user = userEvent.setup();
    useGameStore.setState({ gameState: inGame(), legalActions: [goose(GOOSE_A, [FOOD_A, FOOD_B])] });
    render(<ManaPanel />);

    const button = screen.getByRole('button', { name: /Gilded Goose/ });
    button.focus();
    await user.keyboard('{Enter}');
    await user.keyboard('{Escape}');

    expect(screen.queryByRole('group')).not.toBeInTheDocument();
    expect(button).toHaveFocus();
    expect(mockActivateManaAbility).not.toHaveBeenCalled();

    await user.keyboard('{Enter}');
    await user.tab();
    await user.keyboard('{Enter}');
    expect(mockActivateManaAbility).toHaveBeenCalledWith(GOOSE_A, GOOSE_MANA_INDEX, FOOD_B);
  });

  it('leaves out the Food being paid for', async () => {
    const user = userEvent.setup();
    useGameStore.setState({ gameState: inGame(), legalActions: [goose(GOOSE_A, [FOOD_A, FOOD_B])] });
    useUiStore.getState().startCasting({ objectId: FOOD_A, cardName: 'Food', manaValue: 2, abilityIndex: 0 });
    render(<ManaPanel />);

    await user.click(screen.getByRole('button', { name: 'Gilded Goose {G} {T}, Sacrifice Food' }));
    expect(mockActivateManaAbility).toHaveBeenCalledWith(GOOSE_A, GOOSE_MANA_INDEX, FOOD_B);
  });
});
