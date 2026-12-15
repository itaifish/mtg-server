import { act } from 'react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { CastingOverlay } from '../CastingOverlay';
import { useGameStore } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameStatus, LegalActionType, ManaType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction, ManaPoolInfo } from '@/types/models';

const mockActivateManaAbility = vi.fn();
const mockActivateAbility = vi.fn();
const mockCastSpell = vi.fn();
let mockIsLoading = false;

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({
    activateManaAbility: mockActivateManaAbility,
    activateAbility: mockActivateAbility,
    castSpell: mockCastSpell,
    isLoading: mockIsLoading,
    error: null,
  }),
}));

vi.mock('../useCardOracle', () => ({
  useCardOracle: () => ({ data: null, loading: false }),
}));

const SPELL_ID = 1;
const FIRST_MOUNTAIN = 10;
const SECOND_MOUNTAIN = 11;
const THIRD_MOUNTAIN = 12;
const STALE_X = 5;
const ANNOUNCED_X = 2;

function pool(amounts: Partial<Record<keyof ManaPoolInfo, number>> = {}): ManaPoolInfo {
  const slot = (key: keyof ManaPoolInfo) => ({ unrestricted: amounts[key] ?? 0 });
  return {
    white: slot('white'),
    blue: slot('blue'),
    black: slot('black'),
    red: slot('red'),
    green: slot('green'),
    colorless: slot('colorless'),
  };
}

function mountain(objectId: number): LegalAction {
  return { actionType: LegalActionType.ACTIVATE_MANA_ABILITY, objectId, abilityIndex: 0, manaProduced: pool({ red: 1 }) };
}

function state(manaPool: ManaPoolInfo, actionCount: number): GetGameStateResponse {
  return {
    gameId: 'g1',
    status: GameStatus.IN_PROGRESS,
    players: [
      { playerId: 'p1', name: 'Alice', lifeTotal: 20, ready: true, handSize: 1, librarySize: 50, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0, manaPool },
    ],
    turnNumber: 1,
    actionCount,
    priorityPlayerId: 'p1',
    activePlayerId: 'p1',
    hand: [{ objectId: SPELL_ID, name: 'Fireblast Twin', oracleId: 'twin', cardTypes: ['Instant'], manaCost: ['{R}', '{R}'], manaValue: 2 }],
  };
}

function deferred(): { promise: Promise<void>; resolve: () => void } {
  let resolve = () => {};
  const promise = new Promise<void>((done) => { resolve = done; });
  return { promise, resolve };
}

describe('CastingOverlay while an action is in flight', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mockIsLoading = false;
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ playerId: 'p1', gameId: 'g1' });
  });

  it('taps once per action count, even when a poll lands while the tap is in flight', async () => {
    const firstTap = deferred();
    mockActivateManaAbility.mockReturnValueOnce(firstTap.promise).mockReturnValueOnce(deferred().promise);
    useGameStore.setState({
      gameState: state(pool(), 0),
      legalActions: [mountain(FIRST_MOUNTAIN), mountain(SECOND_MOUNTAIN), mountain(THIRD_MOUNTAIN)],
    });
    useUiStore.setState({
      autoTapLands: true,
      pendingCast: { objectId: SPELL_ID, cardName: 'Fireblast Twin', manaValue: 2, manaCost: ['{R}', '{R}'] },
    });
    render(<CastingOverlay />);

    await waitFor(() => expect(mockActivateManaAbility).toHaveBeenCalledTimes(1));
    act(() => useGameStore.setState({ gameState: state(pool(), 0) }));
    expect(mockActivateManaAbility).toHaveBeenCalledTimes(1);

    await act(async () => {
      useGameStore.setState({
        gameState: state(pool({ red: 1 }), 1),
        legalActions: [mountain(SECOND_MOUNTAIN), mountain(THIRD_MOUNTAIN)],
      });
      firstTap.resolve();
      await firstTap.promise;
    });

    await waitFor(() => expect(mockActivateManaAbility).toHaveBeenCalledTimes(2));
    expect(mockActivateManaAbility).toHaveBeenNthCalledWith(2, SECOND_MOUNTAIN, 0);
    act(() => useGameStore.setState({ gameState: state(pool({ red: 1 }), 1) }));
    expect(mockActivateManaAbility).toHaveBeenCalledTimes(2);
  });

  it('tries the next source when the server refuses a tap and the action count stays the same', async () => {
    mockActivateManaAbility.mockResolvedValueOnce(undefined).mockReturnValueOnce(deferred().promise);
    useGameStore.setState({
      gameState: state(pool(), 0),
      legalActions: [mountain(FIRST_MOUNTAIN), mountain(SECOND_MOUNTAIN), mountain(THIRD_MOUNTAIN)],
    });
    useUiStore.setState({
      autoTapLands: true,
      pendingCast: { objectId: SPELL_ID, cardName: 'Fireblast Twin', manaValue: 2, manaCost: ['{R}', '{R}'] },
    });
    render(<CastingOverlay />);

    await waitFor(() => expect(mockActivateManaAbility).toHaveBeenCalledTimes(2));
    expect(mockActivateManaAbility).toHaveBeenNthCalledWith(2, SECOND_MOUNTAIN, 0);
  });

  it('does not tap while another action is loading', () => {
    mockIsLoading = true;
    useGameStore.setState({ gameState: state(pool(), 0), legalActions: [mountain(FIRST_MOUNTAIN)] });
    useUiStore.setState({
      autoTapLands: true,
      pendingCast: { objectId: SPELL_ID, cardName: 'Fireblast Twin', manaValue: 2, manaCost: ['{R}', '{R}'] },
    });
    render(<CastingOverlay />);

    expect(mockActivateManaAbility).not.toHaveBeenCalled();
  });
});

describe('CastingOverlay announced X', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mockIsLoading = false;
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ playerId: 'p1', gameId: 'g1' });
  });

  it('sends X=0 explicitly so the server does not ask for X again', async () => {
    useGameStore.setState({ gameState: state(pool(), 0), legalActions: [] });
    useUiStore.setState({
      pendingCast: { objectId: SPELL_ID, cardName: 'Chalice of the Void', manaValue: 0, manaCost: ['{X}', '{X}'] },
    });
    render(<CastingOverlay />);

    fireEvent.click(screen.getByText('Continue'));
    fireEvent.click(screen.getByText('Cast'));

    await waitFor(() => expect(mockCastSpell).toHaveBeenCalled());
    expect(mockCastSpell).toHaveBeenCalledWith(SPELL_ID, [{ paidWith: [] }, { paidWith: [] }], undefined, 0);
  });

  it('clears a stale announced X when a spell is cast', async () => {
    useUiStore.getState().setAnnouncedX(STALE_X);
    useGameStore.setState({ gameState: state(pool({ red: 1 }), 0), legalActions: [] });
    useUiStore.setState({
      pendingCast: { objectId: SPELL_ID, cardName: 'Shock', manaValue: 1, manaCost: ['{R}'] },
    });
    render(<CastingOverlay />);

    fireEvent.click(screen.getByText('Cast'));

    await waitFor(() => expect(mockCastSpell).toHaveBeenCalled());
    expect(useUiStore.getState().announcedX).toBeNull();
  });

  it('clears the announced X of an ability once the server has not asked for it', async () => {
    useGameStore.setState({ gameState: state(pool({ colorless: ANNOUNCED_X }), 0), legalActions: [] });
    useUiStore.setState({
      pendingCast: {
        objectId: SPELL_ID, cardName: 'Engine', manaValue: 0, manaCost: ['{X}'], abilityIndex: 0,
      },
    });
    render(<CastingOverlay />);

    for (let step = 0; step < ANNOUNCED_X; step++) fireEvent.click(screen.getByLabelText('Increase X'));
    fireEvent.click(screen.getByText('Continue'));
    fireEvent.click(screen.getByText('Activate'));

    await waitFor(() => expect(mockActivateAbility).toHaveBeenCalled());
    expect(mockActivateAbility.mock.calls[0][2]).toEqual([{ paidWith: [ManaType.COLORLESS, ManaType.COLORLESS] }]);
    expect(useUiStore.getState().announcedX).toBeNull();
  });

  it('keeps the announced X of an ability while the server asks for a number', async () => {
    mockActivateAbility.mockImplementationOnce(async () => {
      useGameStore.setState({
        gameState: {
          ...state(pool(), 1),
          pendingDecision: { playerId: 'p1', prompt: 'Choose X', decision: { chooseNumber: { min: 0, max: 3 } } },
        },
      });
    });
    useGameStore.setState({ gameState: state(pool(), 0), legalActions: [] });
    useUiStore.setState({
      pendingCast: {
        objectId: SPELL_ID, cardName: 'Engine', manaValue: 0, manaCost: ['{X}'], abilityIndex: 0,
      },
    });
    render(<CastingOverlay />);

    fireEvent.click(screen.getByText('Continue'));
    fireEvent.click(screen.getByText('Activate'));

    await waitFor(() => expect(mockActivateAbility).toHaveBeenCalled());
    await waitFor(() => expect(useUiStore.getState().pendingCast).toBeNull());
    expect(useUiStore.getState().announcedX).toBe(0);
  });
});
