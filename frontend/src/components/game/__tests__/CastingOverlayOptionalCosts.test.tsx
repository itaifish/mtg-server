import { beforeEach, describe, expect, it, vi } from 'vitest';
import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { CastingOverlay } from '../CastingOverlay';
import { useGameStore } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { CastWay, GameStatus, LegalActionType, ManaType, TargetKind } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import { ManaRestriction } from '@/types/models';
import type { LegalAction, ManaPoolInfo, OptionalCost } from '@/types/models';

const mockActivateManaAbility = vi.fn();
const mockActivateAbility = vi.fn();
const mockCastSpell = vi.fn();

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({
    activateManaAbility: mockActivateManaAbility,
    activateAbility: mockActivateAbility,
    castSpell: mockCastSpell,
    isLoading: false,
    error: null,
  }),
}));

vi.mock('../useCardOracle', () => ({
  useCardOracle: () => ({ data: null, loading: false }),
}));

const TRAINER_ID = 1;
const FIRST_ISLAND_ID = 10;
const OFFSPRING_INDEX = 0;
const MANA_COST_BLUE = 2;
const OFFSPRING_BLUE = 4;
const OFFSPRING: OptionalCost = {
  index: OFFSPRING_INDEX,
  label: 'Offspring',
  manaCost: ['{4}'],
  totalManaCost: ['{1}', '{U}', '{4}'],
};
const KICKER: OptionalCost = {
  index: 1,
  label: 'Kicker',
  manaCost: ['{1}'],
  totalManaCost: ['{1}', '{U}', '{1}'],
};
const TRAINER_NAME = 'Thundertrap Trainer';
const TRAINER_COST = ['{1}', '{U}'];
const START_ACTION_COUNT = 0;
const UNPAYABLE_NOTE = /^Offspring: Your mana pool and untapped lands cannot pay this cost too\.$/;
const OPTIONAL_GROUP = { name: 'Optional costs' };

function pool(blue: number): ManaPoolInfo {
  return {
    white: { unrestricted: 0 },
    blue: { unrestricted: blue },
    black: { unrestricted: 0 },
    red: { unrestricted: 0 },
    green: { unrestricted: 0 },
    colorless: { unrestricted: 0 },
  };
}

function state(blue: number, actionCount = START_ACTION_COUNT): GetGameStateResponse {
  return {
    gameId: 'g1',
    status: GameStatus.IN_PROGRESS,
    players: [
      { playerId: 'p1', name: 'Alice', lifeTotal: 20, ready: true, handSize: 1, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0, manaPool: pool(blue) },
    ],
    turnNumber: 1,
    actionCount,
    priorityPlayerId: 'p1',
    activePlayerId: 'p1',
  };
}

function islands(count: number): LegalAction[] {
  return Array.from({ length: count }, (_, index) => ({
    actionType: LegalActionType.ACTIVATE_MANA_ABILITY,
    objectId: FIRST_ISLAND_ID + index,
    abilityIndex: 0,
    manaProduced: pool(1),
  }));
}

function setUp(blueInPool: number, untappedIslands: number, optionalCosts: OptionalCost[] = [OFFSPRING]) {
  useGameStore.setState({
    gameState: state(blueInPool),
    legalActions: [
      { actionType: LegalActionType.CAST_SPELL, objectId: TRAINER_ID, manaCost: TRAINER_COST, optionalCosts },
      ...islands(untappedIslands),
    ],
    legalActionsActionCount: START_ACTION_COUNT,
  });
  useUiStore.setState({
    pendingCast: { objectId: TRAINER_ID, cardName: TRAINER_NAME, manaValue: 2, manaCost: TRAINER_COST },
  });
}

function blue(amount: number) {
  return { paidWith: Array.from({ length: amount }, () => ManaType.BLUE) };
}

describe('CastingOverlay optional additional costs', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ playerId: 'p1', gameId: 'g1' });
  });

  it('sends offspring chosen before payment with a payment for the whole total', async () => {
    setUp(MANA_COST_BLUE + OFFSPRING_BLUE, 0);
    render(<CastingOverlay />);

    await userEvent.click(screen.getByRole('button', { name: /Offspring/ }));
    expect(screen.getByRole('button', { name: /Offspring/ })).toHaveAttribute('aria-pressed', 'true');
    await userEvent.click(screen.getByRole('button', { name: 'Continue' }));
    expect(screen.getByText('Optional costs: Offspring')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Cast' }));

    await waitFor(() => expect(mockCastSpell).toHaveBeenCalledWith(
      TRAINER_ID,
      [blue(1), blue(1), blue(OFFSPRING_BLUE)],
      undefined,
      undefined,
      undefined,
      [OFFSPRING_INDEX],
    ));
  });

  it('sends an empty list when the player pays no optional cost', async () => {
    setUp(MANA_COST_BLUE, OFFSPRING_BLUE);
    render(<CastingOverlay />);

    await userEvent.click(screen.getByRole('button', { name: 'Continue' }));
    await userEvent.click(screen.getByRole('button', { name: 'Cast' }));

    await waitFor(() => expect(mockCastSpell).toHaveBeenCalledWith(
      TRAINER_ID,
      [blue(1), blue(1)],
      undefined,
      undefined,
      undefined,
      [],
    ));
    expect(mockActivateManaAbility).not.toHaveBeenCalled();
  });

  it('taps lands for the offspring mana when paying automatically', async () => {
    setUp(MANA_COST_BLUE, OFFSPRING_BLUE);
    render(<CastingOverlay />);

    await userEvent.click(screen.getByRole('button', { name: /Offspring/ }));
    await userEvent.click(screen.getByRole('button', { name: 'Continue' }));
    expect(screen.getByRole('button', { name: 'Cast' })).toBeDisabled();
    await userEvent.click(screen.getByRole('button', { name: 'Pay automatically' }));

    await waitFor(() => expect(mockActivateManaAbility).toHaveBeenCalledWith(expect.any(Number), 0));
    expect(mockCastSpell).not.toHaveBeenCalled();
  });

  it('skips the step when the pool and the lands can pay no listed cost', async () => {
    setUp(MANA_COST_BLUE, 0);
    render(<CastingOverlay />);

    expect(screen.queryByRole('group', OPTIONAL_GROUP)).not.toBeInTheDocument();
    expect(screen.getByText(UNPAYABLE_NOTE)).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Cast' }));

    await waitFor(() => expect(mockCastSpell).toHaveBeenCalledWith(
      TRAINER_ID,
      [blue(1), blue(1)],
      undefined,
      undefined,
      undefined,
      [],
    ));
  });

  it('casts with no optional cost under auto-tap when none is payable', async () => {
    setUp(MANA_COST_BLUE, 0);
    useUiStore.setState({ autoTapLands: true, autoPassWhenIdle: false });
    render(<CastingOverlay />);

    await waitFor(() => expect(mockCastSpell).toHaveBeenCalledWith(
      TRAINER_ID,
      [blue(1), blue(1)],
      undefined,
      undefined,
      undefined,
      [],
    ));
  });

  it('keeps the step when one of the listed costs is payable', () => {
    setUp(MANA_COST_BLUE + 1, 0, [OFFSPRING, KICKER]);
    render(<CastingOverlay />);

    expect(screen.getByRole('group', OPTIONAL_GROUP)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /Offspring/ })).toBeDisabled();
    expect(screen.getByRole('button', { name: /Kicker/ })).toBeEnabled();
  });

  it('keeps the step skipped when a tapped land is still listed beside its mana in the pool', () => {
    const untapped = OFFSPRING_BLUE - 1;
    setUp(MANA_COST_BLUE, untapped);
    render(<CastingOverlay />);
    expect(screen.queryByRole('group', OPTIONAL_GROUP)).not.toBeInTheDocument();

    act(() => useGameStore.setState({ gameState: state(MANA_COST_BLUE + 1, START_ACTION_COUNT + 1) }));

    expect(screen.queryByRole('group', OPTIONAL_GROUP)).not.toBeInTheDocument();
    expect(screen.getByText(UNPAYABLE_NOTE)).toBeInTheDocument();
  });

  it('keeps the step while the legal actions are older than the game state', () => {
    setUp(MANA_COST_BLUE, 0);
    useGameStore.setState({ gameState: state(MANA_COST_BLUE, START_ACTION_COUNT + 1) });
    render(<CastingOverlay />);

    expect(screen.getByRole('button', { name: /Offspring/ })).toBeDisabled();
  });

  it('keeps the step while restricted mana waits for the card text', () => {
    setUp(MANA_COST_BLUE, 0);
    const restricted = {
      ...pool(MANA_COST_BLUE),
      colorless: { unrestricted: 0, restricted: [{ amount: OFFSPRING_BLUE, restriction: ManaRestriction.ELDRAZI_SPELL_OR_ABILITY }] },
    };
    const game = state(MANA_COST_BLUE);
    useGameStore.setState({
      gameState: {
        ...game,
        players: game.players.map((player) => ({ ...player, manaPool: restricted })),
        hand: [{ objectId: TRAINER_ID, name: TRAINER_NAME, oracleId: 'oracle-trainer', cardTypes: ['Creature'], manaCost: TRAINER_COST, manaValue: 2 }],
      },
    });
    render(<CastingOverlay />);

    expect(screen.getByRole('button', { name: /Offspring/ })).toBeDisabled();
  });

  it('decides on the cost of the way the caster chose', async () => {
    const creature = 50;
    const bestowBlue = 1;
    setUp(bestowBlue + OFFSPRING_BLUE, 0);
    useGameStore.setState({
      legalActions: [{
        actionType: LegalActionType.CAST_SPELL,
        objectId: TRAINER_ID,
        manaCost: TRAINER_COST,
        optionalCosts: [OFFSPRING],
        alternativeCosts: [{ castWay: CastWay.BESTOW, manaCost: ['{U}'] }],
      }],
    });
    useUiStore.setState({
      pendingCast: {
        objectId: TRAINER_ID,
        cardName: TRAINER_NAME,
        manaValue: 2,
        manaCost: TRAINER_COST,
        bestowTarget: { validKinds: [TargetKind.CREATURE], legalTargets: [{ object: { objectId: creature } }] },
      },
    });
    render(<CastingOverlay />);

    await userEvent.click(screen.getByRole('button', { name: 'Bestow onto a creature' }));

    expect(screen.getByRole('button', { name: /Offspring/ })).toBeEnabled();
  });

  it('waits for the optional costs before tapping lands with auto-tap on', () => {
    setUp(0, MANA_COST_BLUE + OFFSPRING_BLUE);
    useUiStore.setState({ autoTapLands: true, autoPassWhenIdle: false });
    render(<CastingOverlay />);

    expect(screen.getByRole('group', { name: 'Optional costs' })).toBeInTheDocument();
    expect(mockActivateManaAbility).not.toHaveBeenCalled();
  });
});
