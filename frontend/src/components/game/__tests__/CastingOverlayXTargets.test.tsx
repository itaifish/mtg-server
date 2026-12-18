import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { CastingOverlay } from '../CastingOverlay';
import { X_TARGET_NOTE, xTargetHint } from '../xTargetLimit';
import { useGameStore } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameStatus, TargetKind } from '@/types/enums';
import type { CardInfo, GetGameStateResponse } from '@/types/api';
import type { ManaPoolInfo, TargetRequirement } from '@/types/models';

const mockActivateAbility = vi.fn();

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({
    activateManaAbility: vi.fn(),
    activateAbility: mockActivateAbility,
    castSpell: vi.fn(),
    isLoading: false,
    error: null,
  }),
}));

vi.mock('../useCardOracle', () => ({
  useCardOracle: () => ({ data: null, loading: false }),
}));

const TAMESHI_ID = 1;
const REANIMATE = 0;
const CHARBELCHER_ID = 20;
const SPELLBOMB_ID = 21;
const CHARBELCHER_MANA_VALUE = 4;
const SPELLBOMB_MANA_VALUE = 1;
const TAMESHI_ABILITY =
  "{X}{W}, Return a land you control to its owner's hand: Return target artifact or enchantment card with mana value X or less from your graveyard to the battlefield";

function card(objectId: number, name: string, manaValue: number): CardInfo {
  return { objectId, name, oracleId: name, cardTypes: ['Artifact'], manaValue };
}

function pool(white: number, colorless: number): ManaPoolInfo {
  const none = { unrestricted: 0 };
  return { white: { unrestricted: white }, blue: none, black: none, red: none, green: none, colorless: { unrestricted: colorless } };
}

function setState() {
  const state: GetGameStateResponse = {
    gameId: 'g1',
    status: GameStatus.IN_PROGRESS,
    players: [
      { playerId: 'p1', name: 'Alice', lifeTotal: 20, ready: true, handSize: 0, librarySize: 50, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0, manaPool: pool(1, CHARBELCHER_MANA_VALUE) },
    ],
    turnNumber: 1,
    actionCount: 0,
    priorityPlayerId: 'p1',
    activePlayerId: 'p1',
    graveyards: [{
      playerId: 'p1',
      cards: [card(CHARBELCHER_ID, 'Goblin Charbelcher', CHARBELCHER_MANA_VALUE), card(SPELLBOMB_ID, 'Spellbomb', SPELLBOMB_MANA_VALUE)],
    }],
  };
  useGameStore.setState({ gameState: state, legalActions: [] });
}

const GRAVEYARD_ARTIFACT: TargetRequirement = {
  validKinds: [TargetKind.ARTIFACT],
  legalTargets: [{ object: { objectId: CHARBELCHER_ID } }, { object: { objectId: SPELLBOMB_ID } }],
};

function startActivating() {
  useUiStore.setState({
    pendingCast: {
      objectId: TAMESHI_ID,
      cardName: 'Tameshi, Reality Architect',
      manaValue: 3,
      manaCost: ['{X}', '{W}'],
      targetRequirements: [GRAVEYARD_ARTIFACT],
      abilityIndex: REANIMATE,
      abilityDescription: TAMESHI_ABILITY,
    },
  });
}

function announceAndChooseTargets(increases: number) {
  for (let step = 0; step < increases; step++) fireEvent.click(screen.getByLabelText('Increase X'));
  fireEvent.click(screen.getByText('Continue'));
  fireEvent.click(screen.getByText('Choose Targets'));
}

describe('CastingOverlay targets with mana value X or less', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ playerId: 'p1', gameId: 'g1' });
    setState();
    startActivating();
  });

  it('starts X at the smallest mana value among the targets and says why', () => {
    render(<CastingOverlay />);

    expect(screen.getByLabelText('X value').textContent).toBe(String(SPELLBOMB_MANA_VALUE));
    expect(screen.getByLabelText('Decrease X')).toBeDisabled();
    expect(screen.getByText(new RegExp(X_TARGET_NOTE))).toBeInTheDocument();
  });

  it('offers only the targets with mana value X or less and sends that X', async () => {
    render(<CastingOverlay />);
    announceAndChooseTargets(0);

    expect(screen.getByText(xTargetHint(SPELLBOMB_MANA_VALUE))).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Target Spellbomb (in your graveyard)' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Target Goblin Charbelcher (in your graveyard)' })).toBeNull();
    expect(useUiStore.getState().targetingMode?.legalTargets).toEqual([[{ object: { objectId: SPELLBOMB_ID } }]]);

    fireEvent.click(screen.getByRole('button', { name: 'Target Spellbomb (in your graveyard)' }));
    fireEvent.click(screen.getByText('Activate'));

    await waitFor(() => expect(mockActivateAbility).toHaveBeenCalled());
    expect(mockActivateAbility.mock.calls[0][3]).toEqual([{ object: { objectId: SPELLBOMB_ID } }]);
    expect(mockActivateAbility.mock.calls[0][2]).toHaveLength(2);
  });

  it('offers a larger target once X covers its mana value', () => {
    render(<CastingOverlay />);
    announceAndChooseTargets(CHARBELCHER_MANA_VALUE - SPELLBOMB_MANA_VALUE);

    expect(screen.getByRole('button', { name: 'Target Goblin Charbelcher (in your graveyard)' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Target Spellbomb (in your graveyard)' })).toBeInTheDocument();
  });

  it('leaves the targets of an ability with no X limit alone', () => {
    useUiStore.setState({
      pendingCast: { ...useUiStore.getState().pendingCast!, abilityDescription: '{X}{W}: Return target artifact card from your graveyard to the battlefield' },
    });
    render(<CastingOverlay />);

    expect(screen.getByLabelText('X value').textContent).toBe('0');
    announceAndChooseTargets(0);

    expect(screen.getByRole('button', { name: 'Target Goblin Charbelcher (in your graveyard)' })).toBeInTheDocument();
    expect(screen.queryByText(xTargetHint(0))).toBeNull();
  });
});
