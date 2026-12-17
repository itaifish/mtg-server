import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import { CastingOverlay } from '../CastingOverlay';
import type { CardOracle } from '../useCardOracle';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import type { GetGameStateResponse, PermanentInfo } from '@/types/api';
import { ManaRestriction } from '@/types/models';
import type { ManaPoolInfo } from '@/types/models';
import { BEARS, GAME_ID, IN_GAME, ME } from './gameA11yFixtures';

const ENDBRINGER = 90;
const ENDBRINGER_NAME = 'Endbringer';
const BEARS_NAME = 'Grizzly Bears';
const ONE_GENERIC = ['{1}'];
const NO_MANA = { unrestricted: 0 };

const ORACLE_BY_NAME: Record<string, CardOracle> = {
  [ENDBRINGER_NAME]: { name: ENDBRINGER_NAME, typeLine: 'Creature \u2014 Eldrazi', oracleText: '', manaCost: '{5}{C}' },
  [BEARS_NAME]: { name: BEARS_NAME, typeLine: 'Creature \u2014 Bear', oracleText: '', manaCost: '{1}{G}' },
};

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({
    castSpell: vi.fn(),
    activateAbility: vi.fn(),
    activateManaAbility: vi.fn(),
    isLoading: false,
    error: null,
  }),
}));
vi.mock('../useCardOracle', () => ({
  useCardOracle: (cardName?: string) => ({ data: cardName ? ORACLE_BY_NAME[cardName] ?? null : null, loading: false }),
}));

/** CR 106.6: the mana of Eldrazi Temple, for colorless Eldrazi spells and abilities of colorless Eldrazi. */
const ELDRAZI_MANA: ManaPoolInfo = {
  white: NO_MANA,
  blue: NO_MANA,
  black: NO_MANA,
  red: NO_MANA,
  green: NO_MANA,
  colorless: { unrestricted: 0, restricted: [{ amount: 2, restriction: ManaRestriction.ELDRAZI_SPELL_OR_ABILITY }] },
};

const ENDBRINGER_PERMANENT: PermanentInfo = {
  objectId: ENDBRINGER, name: ENDBRINGER_NAME, oracleId: 'oracle-endbringer', controller: ME, owner: ME,
  cardTypes: ['Creature'], subtypes: ['Eldrazi'], tapped: false, summoningSick: false, damageMarked: 0,
  counters: [], keywords: [], power: 5, toughness: 5,
};

const WITH_ELDRAZI_MANA: GetGameStateResponse = {
  ...IN_GAME,
  stack: [],
  battlefield: [...IN_GAME.battlefield!, ENDBRINGER_PERMANENT],
  players: IN_GAME.players.map((player) => (player.playerId === ME ? { ...player, manaPool: ELDRAZI_MANA } : player)),
};

function activate(objectId: number, cardName: string) {
  useUiStore.setState({
    pendingCast: { objectId, cardName, manaValue: 0, manaCost: ONE_GENERIC, abilityIndex: 0, abilityDescription: 'Draw a card' },
  });
  render(<CastingOverlay />);
}

describe('CastingOverlay Eldrazi mana for an ability', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ gameId: GAME_ID, playerId: ME });
    useGameStore.setState({ gameState: WITH_ELDRAZI_MANA, legalActions: [] });
  });

  it('pays for an ability of a colorless Eldrazi permanent', () => {
    activate(ENDBRINGER, ENDBRINGER_NAME);

    expect(screen.getByRole('button', { name: 'Activate' })).toBeEnabled();
  });

  it('does not pay for an ability of another permanent', () => {
    activate(BEARS, BEARS_NAME);

    expect(screen.getByRole('button', { name: 'Activate' })).toBeDisabled();
  });
});
