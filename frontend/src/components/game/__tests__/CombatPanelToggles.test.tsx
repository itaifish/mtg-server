import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { CombatPanel } from '../CombatPanel';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import { LegalActionType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction } from '@/types/models';

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({ declareAttackers: vi.fn(), declareBlockers: vi.fn(), isLoading: false }),
}));

const OCELOT_ID = 1;
const RAGAVAN_ID = 2;
const FRESH_BEAR_ID = 3;

function creature(objectId: number, name: string, summoningSick: boolean, keywords: string[] = []) {
  return { objectId, name, controller: 'alice', owner: 'alice', cardTypes: ['Creature'], subtypes: [], power: 1, toughness: 1, tapped: false, summoningSick, damageMarked: 0, counters: [], keywords };
}

describe('CombatPanel attacker toggles', () => {
  beforeEach(() => {
    useUiStore.getState().reset();
    useLobbyStore.setState({ playerId: 'alice' });
    useGameStore.setState({
      legalActions: [{ actionType: LegalActionType.DECLARE_ATTACKERS }] as LegalAction[],
      gameState: {
        players: [{ playerId: 'alice', name: 'Alice' }, { playerId: 'bob', name: 'Bob' }],
        battlefield: [
          creature(OCELOT_ID, 'Ocelot Pride', false),
          creature(RAGAVAN_ID, 'Ragavan, Nimble Pilferer', true, ['Haste']),
          creature(FRESH_BEAR_ID, 'Grizzly Bears', true),
        ],
      } as unknown as GetGameStateResponse,
    });
  });

  it('offers a button for each creature that can attack, including one with haste', () => {
    render(<CombatPanel />);
    expect(screen.getByRole('button', { name: /Ocelot Pride/ })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /Ragavan/ })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /Grizzly Bears/ })).not.toBeInTheDocument();
  });

  it('marks a creature as attacking when its button is pressed', async () => {
    render(<CombatPanel />);
    const ocelot = screen.getByRole('button', { name: /Ocelot Pride/ });
    await userEvent.click(ocelot);
    expect(ocelot).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByRole('button', { name: 'Confirm Attackers (1)' })).toBeInTheDocument();
  });
});
