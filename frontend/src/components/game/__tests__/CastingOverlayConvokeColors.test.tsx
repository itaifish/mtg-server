import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { CastingOverlay } from '../CastingOverlay';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import { GameStatus, LegalActionType } from '@/types/enums';
import type { CardColor, CardInfo, GetGameStateResponse, PermanentInfo } from '@/types/api';
import type { LegalAction } from '@/types/models';
import type { CardOracle } from '../useCardOracle';
import {
  EMPTY, FOREST_A, FOREST_B, FOREST_C, forest, permanent, PLAYER, pool, TAP,
} from '@/utils/__tests__/gooseFoodFixtures';

const mockCastSpell = vi.fn();

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({
    activateManaAbility: vi.fn(),
    castSpell: mockCastSpell,
    isLoading: false,
    error: null,
  }),
}));

const GAME_ID = 'g1';
const CONVOKE_TEXT = 'Convoke (Your creatures can help cast this spell.)';
const CONVOKE_HINT = /The game then asks which creatures to tap for convoke/;
const INSECTS = [60, 61, 62];
const GOBLINS = [70, 71, 72, 73];
const HALFLING = 40;

const CHORD: CardInfo = {
  objectId: 1,
  name: 'Chord of Calling',
  oracleId: 'chord',
  cardTypes: ['Instant'],
  manaCost: ['{X}', '{G}', '{G}', '{G}'],
  manaValue: 3,
};
const STOKE: CardInfo = {
  objectId: 2,
  name: 'Stoke the Flames',
  oracleId: 'stoke',
  cardTypes: ['Instant'],
  manaCost: ['{2}', '{R}', '{R}'],
  manaValue: 4,
};
const ORACLES: Record<string, CardOracle> = {
  [CHORD.name]: { name: CHORD.name, typeLine: 'Instant', oracleText: `${CONVOKE_TEXT}\nSearch your library for a creature card.` },
  [STOKE.name]: { name: STOKE.name, typeLine: 'Instant', oracleText: `${CONVOKE_TEXT}\nStoke the Flames deals 4 damage to any target.` },
};

vi.mock('../useCardOracle', () => ({
  useCardOracle: (cardName?: string) => ({ data: cardName ? ORACLES[cardName] ?? null : null, loading: false }),
}));

function creature(objectId: number, name: string, colors?: CardColor[]): PermanentInfo {
  return { ...permanent(objectId, name, ['Creature']), ...(colors ? { colors } : {}) };
}

function startCast(card: CardInfo, battlefield: PermanentInfo[], legalActions: LegalAction[] = []) {
  const state: GetGameStateResponse = {
    gameId: GAME_ID,
    status: GameStatus.IN_PROGRESS,
    players: [{
      playerId: PLAYER, name: 'Alice', lifeTotal: 20, ready: true, handSize: 1, librarySize: 50,
      poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0, manaPool: EMPTY,
    }],
    turnNumber: 3,
    actionCount: 0,
    priorityPlayerId: PLAYER,
    activePlayerId: PLAYER,
    hand: [card],
    battlefield,
  };
  useGameStore.setState({ gameState: state, legalActions });
  useUiStore.setState({
    autoTapLands: false,
    pendingCast: { objectId: card.objectId, cardName: card.name, manaValue: card.manaValue, manaCost: card.manaCost },
  });
  render(<CastingOverlay />);
}

describe('CastingOverlay convoke by the colors of the permanents', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ gameId: GAME_ID, playerId: PLAYER });
  });

  it('lets three black and green Insect tokens pay {G}{G}{G} of Chord of Calling', async () => {
    startCast(CHORD, INSECTS.map((insect) => creature(insect, 'Insect', ['BLACK', 'GREEN'])));

    expect(screen.getByLabelText('Increase X')).toBeDisabled();
    fireEvent.click(screen.getByText('Continue'));
    const cast = screen.getByText('Cast');
    expect(cast).not.toBeDisabled();
    fireEvent.click(cast);

    await waitFor(() => expect(mockCastSpell).toHaveBeenCalledWith(CHORD.objectId, [], undefined, 0));
  });

  it('counts a token with no colors for generic mana only', () => {
    startCast(CHORD, INSECTS.map((insect) => creature(insect, 'Insect', [])));

    fireEvent.click(screen.getByText('Continue'));
    expect(screen.getByText('Cast')).toBeDisabled();
  });

  it('offers convoke for a spell with no {X} in its cost', async () => {
    startCast(STOKE, GOBLINS.map((goblin) => creature(goblin, 'Goblin', ['RED'])));

    expect(screen.getByText(CONVOKE_HINT)).toBeInTheDocument();
    const cast = screen.getByText('Cast');
    expect(cast).not.toBeDisabled();
    fireEvent.click(cast);

    await waitFor(() => expect(mockCastSpell).toHaveBeenCalledWith(STOKE.objectId, [], undefined, undefined));
  });

  it('stops X at 1 for three Forests and a Delighted Halfling that taps for mana', () => {
    const halflingMana: LegalAction = {
      actionType: LegalActionType.ACTIVATE_MANA_ABILITY,
      objectId: HALFLING,
      abilityIndex: 0,
      manaProduced: pool({ colorless: 1 }),
      costs: [TAP],
    };
    const lands = [FOREST_A, FOREST_B, FOREST_C];
    startCast(
      CHORD,
      [...lands.map((land) => permanent(land, 'Forest', ['Land'])), creature(HALFLING, 'Delighted Halfling', ['GREEN'])],
      [...lands.map(forest), halflingMana],
    );

    fireEvent.click(screen.getByLabelText('Increase X'));
    expect(screen.getByLabelText('X value').textContent).toBe('1');
    expect(screen.getByLabelText('Increase X')).toBeDisabled();
  });
});
