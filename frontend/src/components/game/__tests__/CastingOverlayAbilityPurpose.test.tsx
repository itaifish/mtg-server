import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import { CastingOverlay } from '../CastingOverlay';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import type { GetGameStateResponse } from '@/types/api';
import { ManaRestriction } from '@/types/models';
import type { ManaPoolInfo } from '@/types/models';
import { GAME_ID, IN_GAME, ME } from './gameA11yFixtures';

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({
    castSpell: vi.fn(),
    activateAbility: vi.fn(),
    activateManaAbility: vi.fn(),
    isLoading: false,
    error: null,
  }),
}));
vi.mock('../useCardOracle', () => ({ useCardOracle: () => ({ data: null, loading: false }) }));

const ENT = 80;
const ONE_GENERIC = ['{1}'];
const NO_MANA = { unrestricted: 0 };

/** One green mana that only a creature spell may spend, as Cavern of Souls makes. */
const CREATURE_SPELL_MANA: ManaPoolInfo = {
  white: NO_MANA,
  blue: NO_MANA,
  black: NO_MANA,
  red: NO_MANA,
  green: { unrestricted: 0, restricted: [{ amount: 1, restriction: ManaRestriction.CREATURE_SPELL }] },
  colorless: NO_MANA,
};

const ENT_IN_HAND: GetGameStateResponse = {
  ...IN_GAME,
  stack: [],
  hand: [{ objectId: ENT, name: 'Generous Ent', oracleId: 'oracle-ent', cardTypes: ['Creature'], manaCost: ['{5}', '{G}'], manaValue: 6 }],
  players: IN_GAME.players.map((player) => (player.playerId === ME ? { ...player, manaPool: CREATURE_SPELL_MANA } : player)),
};

const ENT_COST = { objectId: ENT, cardName: 'Generous Ent', manaValue: 6, manaCost: ONE_GENERIC };

describe('CastingOverlay mana restrictions for an ability of a creature card', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ gameId: GAME_ID, playerId: ME });
    useGameStore.setState({ gameState: ENT_IN_HAND, legalActions: [] });
  });

  it('does not pay for cycling with mana for creature spells', () => {
    useUiStore.setState({ pendingCast: { ...ENT_COST, abilityIndex: 0, abilityDescription: 'Forestcycling' } });
    render(<CastingOverlay />);

    expect(screen.getByRole('button', { name: 'Activate' })).toBeDisabled();
  });

  it('pays for the creature spell with the same mana', () => {
    useUiStore.setState({ pendingCast: ENT_COST });
    render(<CastingOverlay />);

    expect(screen.getByRole('button', { name: 'Cast' })).toBeEnabled();
  });
});
