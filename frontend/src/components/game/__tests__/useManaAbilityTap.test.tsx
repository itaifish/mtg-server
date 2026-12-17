import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useManaAbilityTap } from '../useManaAbilityTap';
import { ManaTapSacrificeChoice } from '../ManaTapSacrificeChoice';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import type { MtgApiClient } from '@/api/client';
import type { ActionInput } from '@/types/actions';
import type { GetGameStateResponse } from '@/types/api';
import { GamePhase, GameStatus } from '@/types/enums';
import {
  FOOD_A, FOOD_ABILITY_INDEX, FOOD_B, FOREST_A, GOOSE_A, GOOSE_MANA_INDEX, PLAYER, TWO_GENERIC,
  forest, goose, permanent,
} from '@/utils/__tests__/gooseFoodFixtures';

const GAME_ID = 'g1';
const SPELL_ID = 1;
const FOREST_ABILITY_INDEX = 0;
const NOT_A_CANDIDATE = 99;
const TAP_GOOSE = 'Tap Goose';
const TAP_FOREST = 'Tap Forest';
const ACTIVATE_WITH_FOOD_B = 'Activate with Food B';
const ACTIVATE_WITH_STRAY = 'Activate with a stray permanent';
const CHOICE_NAME = 'Sacrifice which permanent for Gilded Goose?';
const mockSubmitAction = vi.fn();
const mockClient = {} as MtgApiClient;

vi.mock('@/api/hooks', () => ({
  useApiClient: () => mockClient,
}));

const GOOSE = permanent(GOOSE_A, 'Gilded Goose', ['Creature']);
const FOOD_ONE = permanent(FOOD_A, 'Food', ['Artifact']);
const FOOD_TWO = permanent(FOOD_B, 'Food', ['Artifact']);
const FOREST = permanent(FOREST_A, 'Forest', ['Land']);

function inGame(battlefield = [GOOSE, FOOD_ONE, FOOD_TWO, FOREST]): GetGameStateResponse {
  return {
    gameId: GAME_ID,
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

function Harness() {
  const legalActions = useGameStore((s) => s.legalActions);
  const manaTap = useManaAbilityTap(legalActions);
  return (
    <>
      <button onClick={() => manaTap.tapPermanent(GOOSE_A)}>{TAP_GOOSE}</button>
      <button onClick={() => manaTap.tapPermanent(FOREST_A)}>{TAP_FOREST}</button>
      <button onClick={() => manaTap.activate(GOOSE_A, GOOSE_MANA_INDEX, FOOD_B)}>{ACTIVATE_WITH_FOOD_B}</button>
      <button onClick={() => manaTap.activate(GOOSE_A, GOOSE_MANA_INDEX, NOT_A_CANDIDATE)}>{ACTIVATE_WITH_STRAY}</button>
      <ManaTapSacrificeChoice pending={manaTap.pendingSacrifice} />
    </>
  );
}

function sentActions(): ActionInput[] {
  return mockSubmitAction.mock.calls.map((call) => call[3]);
}

function payFor(objectId: number, abilityIndex?: number) {
  useUiStore.getState().startCasting({ objectId, cardName: 'Paid for', manaValue: 2, manaCost: TWO_GENERIC, abilityIndex });
}

function setUp(foods: number[]) {
  useGameStore.setState({
    submitAction: mockSubmitAction,
    gameState: inGame(),
    legalActions: [forest(FOREST_A), goose(GOOSE_A, foods)],
  });
}

describe('useManaAbilityTap', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mockSubmitAction.mockResolvedValue(undefined);
    useLobbyStore.getState().reset();
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ gameId: GAME_ID, playerId: PLAYER });
  });

  it('sends the only Food a tapped Goose can sacrifice', async () => {
    setUp([FOOD_A]);
    render(<Harness />);
    await userEvent.setup().click(screen.getByRole('button', { name: TAP_GOOSE }));

    expect(screen.queryByRole('group')).not.toBeInTheDocument();
    expect(sentActions()).toEqual([
      { activateManaAbility: { objectId: GOOSE_A, abilityIndex: GOOSE_MANA_INDEX, chosenPermanent: FOOD_A } },
    ]);
  });

  it('asks which Food to sacrifice when there are two and sends the chosen one', async () => {
    const user = userEvent.setup();
    setUp([FOOD_A, FOOD_B]);
    render(<Harness />);
    await user.click(screen.getByRole('button', { name: TAP_GOOSE }));

    expect(mockSubmitAction).not.toHaveBeenCalled();
    expect(screen.getByRole('group', { name: CHOICE_NAME })).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: `Sacrifice Food #${FOOD_B}` }));

    expect(screen.queryByRole('group')).not.toBeInTheDocument();
    expect(sentActions()).toEqual([
      { activateManaAbility: { objectId: GOOSE_A, abilityIndex: GOOSE_MANA_INDEX, chosenPermanent: FOOD_B } },
    ]);
  });

  it('sends nothing when the choice is cancelled', async () => {
    const user = userEvent.setup();
    setUp([FOOD_A, FOOD_B]);
    render(<Harness />);
    await user.click(screen.getByRole('button', { name: TAP_GOOSE }));
    await user.click(screen.getByRole('button', { name: 'Cancel' }));

    expect(screen.queryByRole('group')).not.toBeInTheDocument();
    expect(mockSubmitAction).not.toHaveBeenCalled();
  });

  it('sends the other Food and the Food being eaten without asking', async () => {
    setUp([FOOD_A, FOOD_B]);
    payFor(FOOD_A, FOOD_ABILITY_INDEX);
    render(<Harness />);
    await userEvent.setup().click(screen.getByRole('button', { name: TAP_GOOSE }));

    expect(screen.queryByRole('group')).not.toBeInTheDocument();
    expect(sentActions()).toEqual([{
      activateManaAbility: {
        objectId: GOOSE_A, abilityIndex: GOOSE_MANA_INDEX, payingFor: FOOD_A, chosenPermanent: FOOD_B,
      },
    }]);
  });

  it('asks while a spell is cast and sends the spell with the chosen Food', async () => {
    const user = userEvent.setup();
    setUp([FOOD_A, FOOD_B]);
    payFor(SPELL_ID);
    render(<Harness />);
    await user.click(screen.getByRole('button', { name: TAP_GOOSE }));
    await user.click(screen.getByRole('button', { name: `Sacrifice Food #${FOOD_A}` }));

    expect(sentActions()).toEqual([{
      activateManaAbility: {
        objectId: GOOSE_A, abilityIndex: GOOSE_MANA_INDEX, payingFor: SPELL_ID, chosenPermanent: FOOD_A,
      },
    }]);
  });

  it('sends a chosen permanent the action already names', async () => {
    setUp([FOOD_A, FOOD_B]);
    render(<Harness />);
    await userEvent.setup().click(screen.getByRole('button', { name: ACTIVATE_WITH_FOOD_B }));

    expect(screen.queryByRole('group')).not.toBeInTheDocument();
    expect(sentActions()).toEqual([
      { activateManaAbility: { objectId: GOOSE_A, abilityIndex: GOOSE_MANA_INDEX, chosenPermanent: FOOD_B } },
    ]);
  });

  it('asks when the action names a permanent the ability cannot sacrifice', async () => {
    setUp([FOOD_A, FOOD_B]);
    render(<Harness />);
    await userEvent.setup().click(screen.getByRole('button', { name: ACTIVATE_WITH_STRAY }));

    expect(mockSubmitAction).not.toHaveBeenCalled();
    expect(screen.getByRole('group', { name: CHOICE_NAME })).toBeInTheDocument();
  });

  it('taps a land with no sacrifice', async () => {
    setUp([FOOD_A, FOOD_B]);
    render(<Harness />);
    await userEvent.setup().click(screen.getByRole('button', { name: TAP_FOREST }));

    expect(sentActions()).toEqual([
      { activateManaAbility: { objectId: FOREST_A, abilityIndex: FOREST_ABILITY_INDEX } },
    ]);
  });

  it('opens the ability picker for a permanent with two mana abilities', async () => {
    const second = { ...goose(GOOSE_A, [FOOD_A]), abilityIndex: GOOSE_MANA_INDEX + 1 };
    useGameStore.setState({
      submitAction: mockSubmitAction,
      gameState: inGame(),
      legalActions: [goose(GOOSE_A, [FOOD_A]), second],
    });
    render(<Harness />);
    await userEvent.setup().click(screen.getByRole('button', { name: TAP_GOOSE }));

    expect(mockSubmitAction).not.toHaveBeenCalled();
    expect(useUiStore.getState().manaAbilityPicker?.objectId).toBe(GOOSE_A);
    expect(useUiStore.getState().manaAbilityPicker?.abilities).toHaveLength(2);
  });
});
