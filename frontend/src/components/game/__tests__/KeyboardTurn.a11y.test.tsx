import { beforeEach, describe, expect, it, vi } from 'vitest';
import { act, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import type { UserEvent } from '@testing-library/user-event';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { GamePage } from '../GamePage';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useToastStore } from '@/stores/toastStore';
import { useUiStore } from '@/stores/uiStore';
import { GamePhase, LegalActionType } from '@/types/enums';
import type { ActionInput } from '@/types/actions';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction, ManaPoolInfo } from '@/types/models';
import {
  ATTACK_ACTIONS, BEARS, BEING_ATTACKED, BLOCK_ACTIONS, BOLT, GAME_ID, GOBLIN, IN_GAME, MAIN_PHASE_ACTIONS, ME,
  MOUNTAIN_IN_HAND, OPPONENT,
} from './gameA11yFixtures';

vi.mock('@/api/hooks', () => {
  const client = {};
  return { useApiClient: () => client };
});
vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => undefined }));
vi.mock('../useCardOracle', () => ({ useCardOracle: () => ({ data: undefined, loading: false }) }));

/** WCAG 2.1.1: more presses of Tab than the page has controls, so a control that Tab never reaches fails the test. */
const MAX_TABS = 80;
const ACTION_ARGUMENT = 3;
const TURN_TIMEOUT_MS = 30000;
const NO_MANA = { unrestricted: 0 };
const ONE_RED: ManaPoolInfo = {
  white: NO_MANA, blue: NO_MANA, black: NO_MANA, red: { unrestricted: 1 }, green: NO_MANA, colorless: NO_MANA,
};

const MY_MAIN_PHASE: GetGameStateResponse = {
  ...IN_GAME,
  stack: [],
  players: [{ ...IN_GAME.players[0], manaPool: ONE_RED }, IN_GAME.players[1]],
};
const LAND_PLAYED: GetGameStateResponse = {
  ...MY_MAIN_PHASE,
  actionCount: 8,
  landsPlayedThisTurn: 1,
  hand: MY_MAIN_PHASE.hand?.filter((card) => card.objectId !== MOUNTAIN_IN_HAND),
};
const BOLT_ON_STACK: GetGameStateResponse = {
  ...LAND_PLAYED,
  actionCount: 9,
  hand: [],
  players: IN_GAME.players,
  stack: [{ name: 'Lightning Bolt', controller: ME, objectId: BOLT }],
};
const DECLARING_ATTACKERS: GetGameStateResponse = { ...BOLT_ON_STACK, actionCount: 10, stack: [], phase: GamePhase.DECLARE_ATTACKERS };
const END_STEP: GetGameStateResponse = { ...DECLARING_ATTACKERS, actionCount: 11, phase: GamePhase.END_STEP };
const ASKED_A_QUESTION: GetGameStateResponse = {
  ...BEING_ATTACKED,
  actionCount: 13,
  combat: undefined,
  pendingDecision: { playerId: ME, prompt: 'Pay 2 life?', decision: { yesNo: {} } },
};

const PASS_ONLY: LegalAction[] = [{ actionType: LegalActionType.PASS_PRIORITY }, { actionType: LegalActionType.CONCEDE }];

const submitAction = vi.fn();

function lastAction(): ActionInput {
  const calls = submitAction.mock.calls;
  return calls[calls.length - 1][ACTION_ARGUMENT] as ActionInput;
}

function serverAnswers(gameState: GetGameStateResponse, legalActions: LegalAction[]) {
  act(() => {
    useGameStore.setState({ gameState, legalActions, legalActionsActionCount: gameState.actionCount });
  });
}

async function tabTo(user: UserEvent, control: HTMLElement) {
  for (let presses = 0; presses < MAX_TABS && document.activeElement !== control; presses += 1) {
    await user.tab();
  }
  expect(control).toHaveFocus();
}

function expectFocusOnPage() {
  expect(document.activeElement).not.toBe(document.body);
}

describe('a turn played with the keyboard only (WCAG 2.1.1, 2.4.3)', () => {
  beforeEach(() => {
    submitAction.mockReset().mockResolvedValue(undefined);
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useUiStore.setState({ autoPassWhenIdle: false, autoTapLands: false });
    useToastStore.getState().clear();
    useLobbyStore.setState({ gameId: GAME_ID, playerId: ME });
    useGameStore.setState({ startPolling: vi.fn(), stopPolling: vi.fn(), submitAction });
  });

  it('plays a land, casts a spell at a target, attacks, passes, blocks and answers a question', async () => {
    const user = userEvent.setup();
    serverAnswers(MY_MAIN_PHASE, MAIN_PHASE_ACTIONS);
    render(
      <MemoryRouter initialEntries={[`/game/${GAME_ID}`]}>
        <Routes>
          <Route path="/game/:gameId" element={<GamePage />} />
        </Routes>
      </MemoryRouter>,
    );
    const actions = screen.getByRole('region', { name: 'Actions' });

    await tabTo(user, screen.getByRole('button', { name: 'Play Mountain' }));
    await user.keyboard('{Enter}');
    expect(lastAction()).toEqual({ playLand: { objectId: MOUNTAIN_IN_HAND } });

    serverAnswers(LAND_PLAYED, MAIN_PHASE_ACTIONS.filter((action) => action.actionType !== LegalActionType.PLAY_LAND));
    await waitFor(() => expect(actions).toHaveFocus());

    await tabTo(user, screen.getByRole('button', { name: /^Cast Lightning Bolt/ }));
    await user.keyboard('{Enter}');
    const casting = await screen.findByRole('group', { name: 'Casting: Lightning Bolt' });
    expect(within(casting).getByRole('button', { name: 'Choose Targets' })).toHaveFocus();
    await user.keyboard('{Enter}');
    expect(casting).toContainElement(document.activeElement as HTMLElement);
    await tabTo(user, within(casting).getByRole('button', { name: 'Target Bob (opponent)' }));
    await user.keyboard('{Enter}');
    expect(within(casting).getByRole('button', { name: 'Cast' })).toHaveFocus();
    await user.keyboard('{Enter}');
    await waitFor(() => expect(lastAction()).toMatchObject({
      castSpell: { objectId: BOLT, targets: [{ player: { playerId: OPPONENT } }] },
    }));
    await waitFor(() => expect(screen.queryByRole('group', { name: 'Casting: Lightning Bolt' })).not.toBeInTheDocument());
    expectFocusOnPage();

    serverAnswers(BOLT_ON_STACK, PASS_ONLY);
    await waitFor(() => expect(actions).toHaveFocus());
    await user.keyboard(' ');
    expect(lastAction()).toEqual({ passPriority: {} });

    serverAnswers(DECLARING_ATTACKERS, [...ATTACK_ACTIONS, ...PASS_ONLY]);
    const attackers = await screen.findByRole('region', { name: 'Declare attackers' });
    const bears = within(attackers).getByRole('button', { name: /Grizzly Bears/ });
    await tabTo(user, bears);
    await user.keyboard(' ');
    expect(bears).toHaveAttribute('aria-pressed', 'true');
    const confirmAttackers = within(attackers).getByRole('button', { name: 'Confirm Attackers (1)' });
    await tabTo(user, confirmAttackers);
    await user.keyboard('{Enter}');
    const confirmation = screen.getByRole('dialog', { name: 'Declare attackers?' });
    expect(confirmation).toContainElement(document.activeElement as HTMLElement);
    await tabTo(user, within(confirmation).getByRole('button', { name: 'Declare Attackers' }));
    await user.keyboard('{Enter}');
    expect(lastAction()).toEqual({ declareAttackers: { attackers: [{ objectId: BEARS, targetPlayerId: OPPONENT }] } });
    expectFocusOnPage();

    serverAnswers(END_STEP, PASS_ONLY);
    await tabTo(user, await screen.findByRole('button', { name: 'Pass Priority' }));
    await user.keyboard('{Enter}');
    expect(lastAction()).toEqual({ passPriority: {} });

    serverAnswers(BEING_ATTACKED, BLOCK_ACTIONS);
    const blockers = await screen.findByRole('region', { name: 'Declare blockers' });
    await tabTo(user, within(blockers).getByRole('button', { name: 'Grizzly Bears blocks Goblin Guide 2/2' }));
    await user.keyboard('{Enter}');
    await tabTo(user, within(blockers).getByRole('button', { name: 'Confirm Blockers (1)' }));
    await user.keyboard('{Enter}');
    expect(lastAction()).toEqual({ declareBlockers: { blockers: [{ objectId: BEARS, blockingId: GOBLIN }] } });

    serverAnswers(ASKED_A_QUESTION, []);
    const question = await screen.findByRole('dialog', { name: 'Game decision' });
    await waitFor(() => expect(question).toContainElement(document.activeElement as HTMLElement));
    await user.keyboard('1');
    await waitFor(() => expect(lastAction()).toMatchObject({ makeChoice: { yesNo: { value: true } } }));
  }, TURN_TIMEOUT_MS);
});
