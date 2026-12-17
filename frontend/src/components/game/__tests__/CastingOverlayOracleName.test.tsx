import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import { CastingOverlay } from '../CastingOverlay';
import { useGameStore } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameStatus } from '@/types/enums';
import { ManaRestriction } from '@/types/models';
import type { CardInfo, GetGameStateResponse } from '@/types/api';
import type { ManaPoolInfo } from '@/types/models';
import type { CardOracle } from '../useCardOracle';

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({ activateManaAbility: vi.fn(), castSpell: vi.fn(), isLoading: false, error: null }),
}));

const SEER_NAME = 'Thought-Knot Seer';
const SEER_ORACLE: CardOracle = {
  name: SEER_NAME,
  typeLine: 'Creature \u2014 Eldrazi',
  oracleText: 'When this creature enters, target opponent reveals their hand.',
};
const oracleLookups = vi.hoisted(() => [] as (string | undefined)[]);

vi.mock('../useCardOracle', () => ({
  useCardOracle: (cardName?: string) => {
    oracleLookups.push(cardName);
    return { data: cardName === 'Thought-Knot Seer' ? SEER_ORACLE : null, loading: false };
  },
}));

const SEER_ID = 3;
const SEER: CardInfo = { objectId: SEER_ID, name: SEER_NAME, oracleId: 'tks', cardTypes: ['Creature'], manaCost: ['{3}', '{C}'], manaValue: 4 };
const EMPTY = { unrestricted: 0 };
const ELDRAZI_TEMPLE_POOL: ManaPoolInfo = {
  white: EMPTY, blue: EMPTY, black: EMPTY, red: EMPTY, green: EMPTY,
  colorless: { unrestricted: 0, restricted: [{ amount: 4, restriction: ManaRestriction.ELDRAZI_SPELL_OR_ABILITY }] },
};

function setState() {
  const state: GetGameStateResponse = {
    gameId: 'g1',
    status: GameStatus.IN_PROGRESS,
    players: [{ playerId: 'p1', name: 'Alice', lifeTotal: 20, ready: true, handSize: 1, librarySize: 50, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0, manaPool: ELDRAZI_TEMPLE_POOL }],
    turnNumber: 1,
    actionCount: 0,
    priorityPlayerId: 'p1',
    activePlayerId: 'p1',
    hand: [SEER],
  };
  useGameStore.setState({ gameState: state, legalActions: [] });
}

describe('CastingOverlay card text lookup', () => {
  beforeEach(() => {
    oracleLookups.length = 0;
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ playerId: 'p1', gameId: 'g1' });
  });

  it('reads the card text by the hand card name when the cast carries a button label', () => {
    setState();
    useUiStore.setState({
      pendingCast: { objectId: SEER_ID, cardName: `Cast ${SEER_NAME}`, manaValue: SEER.manaValue, manaCost: SEER.manaCost },
    });
    render(<CastingOverlay />);

    expect(oracleLookups).toContain(SEER_NAME);
    expect(oracleLookups).not.toContain(`Cast ${SEER_NAME}`);
    expect(screen.getByText('Cast')).not.toBeDisabled();
  });
});
