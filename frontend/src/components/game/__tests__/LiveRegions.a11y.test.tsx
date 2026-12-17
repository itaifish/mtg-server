import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, render, screen } from '@testing-library/react';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { GamePage } from '../GamePage';
import { PriorityIndicator } from '../PriorityIndicator';
import { TurnGuide } from '../TurnGuide';
import { WaitingForOpponent } from '../WaitingForOpponent';
import { ANNOUNCE_SETTLE_MS } from '@/hooks/useSettledValue';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useToastStore } from '@/stores/toastStore';
import { useUiStore } from '@/stores/uiStore';
import { AutoPassMode, GamePhase, GameStatus, LegalActionType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction } from '@/types/models';
import { GAME_ID, IN_GAME, MAIN_PHASE_ACTIONS, ME, OPPONENT } from './gameA11yFixtures';

vi.mock('@/api/hooks', () => {
  const client = {};
  return { useApiClient: () => client };
});
vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => undefined }));
vi.mock('../useCardOracle', () => ({ useCardOracle: () => ({ data: undefined, loading: false }) }));
vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({ playLand: vi.fn(), declareAttackers: vi.fn(), declareBlockers: vi.fn(), isLoading: false }),
}));

const MY_MOVE: GetGameStateResponse = { ...IN_GAME, stack: [] };
const MAIN_PHASE_HINT = 'Your turn: main phase. You can play a land, cast spells or activate abilities. Pass when you are done.';
const NOTHING_TO_PLAY_HINT = 'Your turn: main phase. You have nothing to play right now. Pass to move on.';
const WAITING_HINT = 'Your turn: main phase. Waiting for Bob to act.';
const WAITING_STATUS = 'Waiting for Bob. They have priority.';
const PASS_ONLY: LegalAction[] = [{ actionType: LegalActionType.PASS_PRIORITY }];
const ALMOST_SETTLED_MS = ANNOUNCE_SETTLE_MS - 1;
/** WCAG 4.1.3: every element whose changes a screen reader speaks. */
const SPEAKING = '[role="status"], [role="alert"], [role="log"], [aria-live]';

function setGame(gameState: GetGameStateResponse, legalActions: LegalAction[] = MAIN_PHASE_ACTIONS) {
  act(() => {
    useGameStore.setState({ gameState, legalActions, legalActionsActionCount: gameState.actionCount });
  });
}

function speakingRegionsWith(text: string): Element[] {
  return Array.from(document.querySelectorAll(SPEAKING))
    .filter((region) => region.getAttribute('aria-live') !== 'off' && region.textContent?.includes(text));
}

describe('status messages (WCAG 4.1.3)', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useUiStore.setState({ autoPassWhenIdle: false });
    useToastStore.getState().clear();
    useLobbyStore.setState({ gameId: GAME_ID, playerId: ME });
    useGameStore.setState({ startPolling: vi.fn(), stopPolling: vi.fn(), submitAction: vi.fn().mockResolvedValue(undefined) });
  });
  afterEach(() => vi.useRealTimers());

  describe('the turn hint', () => {
    it('is spoken when the player has to act', () => {
      setGame(MY_MOVE);
      render(<TurnGuide />);
      expect(screen.getByRole('status')).toHaveTextContent(MAIN_PHASE_HINT);
      expect(screen.getAllByText(MAIN_PHASE_HINT)).toHaveLength(1);
    });

    it('is spoken once a new hint has settled, and is on screen in the meantime', () => {
      setGame(MY_MOVE);
      render(<TurnGuide />);
      setGame({ ...MY_MOVE, actionCount: 8 }, PASS_ONLY);

      expect(screen.getByRole('status')).toBeEmptyDOMElement();
      expect(screen.getAllByText(NOTHING_TO_PLAY_HINT)).toHaveLength(1);

      act(() => vi.advanceTimersByTime(ANNOUNCE_SETTLE_MS));
      expect(screen.getByRole('status')).toHaveTextContent(NOTHING_TO_PLAY_HINT);
      expect(screen.getAllByText(NOTHING_TO_PLAY_HINT)).toHaveLength(1);
    });

    it('stays silent for a step the game passes before the hint settles', () => {
      setGame(MY_MOVE);
      render(<TurnGuide />);
      setGame({ ...MY_MOVE, actionCount: 8, phase: GamePhase.END_STEP }, PASS_ONLY);
      act(() => vi.advanceTimersByTime(ALMOST_SETTLED_MS));
      setGame({ ...MY_MOVE, actionCount: 9, phase: GamePhase.END_STEP, priorityPlayerId: OPPONENT }, []);
      act(() => vi.advanceTimersByTime(ANNOUNCE_SETTLE_MS));

      expect(screen.getByRole('status')).toBeEmptyDOMElement();
    });

    it('is shown and not spoken while the opponent has priority', () => {
      setGame({ ...MY_MOVE, priorityPlayerId: OPPONENT }, []);
      render(<TurnGuide />);
      act(() => vi.advanceTimersByTime(ANNOUNCE_SETTLE_MS));

      expect(screen.getByRole('status')).toBeEmptyDOMElement();
      expect(screen.getByText(WAITING_HINT)).toBeInTheDocument();
    });

    it('is not spoken while a decision dialog asks the player, because the dialog is announced', () => {
      setGame({ ...MY_MOVE, pendingDecision: { playerId: ME, prompt: 'Pay 2 life?', decision: { yesNo: {} } } }, []);
      render(<TurnGuide />);
      act(() => vi.advanceTimersByTime(ANNOUNCE_SETTLE_MS));

      expect(screen.getByRole('status')).toBeEmptyDOMElement();
      expect(screen.getByText('Answer the question on screen to continue.')).toBeInTheDocument();
    });

    it('is not spoken while the game passes priority for the player', () => {
      setGame(MY_MOVE);
      act(() => useUiStore.getState().setAutoPassMode(AutoPassMode.UNTIL_STACK_OR_TURN));
      render(<TurnGuide />);
      act(() => vi.advanceTimersByTime(ANNOUNCE_SETTLE_MS));

      expect(screen.getByRole('status')).toBeEmptyDOMElement();
    });
  });

  describe('the wait for the opponent', () => {
    it('is spoken once the opponent has kept priority for the settle time', () => {
      setGame(MY_MOVE);
      render(<WaitingForOpponent />);
      expect(screen.getByRole('status')).toBeEmptyDOMElement();

      setGame({ ...MY_MOVE, priorityPlayerId: OPPONENT }, []);
      expect(screen.getByRole('status')).toBeEmptyDOMElement();
      act(() => vi.advanceTimersByTime(ANNOUNCE_SETTLE_MS));
      expect(screen.getByRole('status')).toHaveTextContent(WAITING_STATUS);
    });

    it('says nothing when priority comes straight back', () => {
      setGame(MY_MOVE);
      render(<WaitingForOpponent />);
      setGame({ ...MY_MOVE, priorityPlayerId: OPPONENT }, []);
      act(() => vi.advanceTimersByTime(ALMOST_SETTLED_MS));
      setGame({ ...MY_MOVE, actionCount: 8 });
      act(() => vi.advanceTimersByTime(ANNOUNCE_SETTLE_MS));

      expect(screen.getByRole('status')).toBeEmptyDOMElement();
    });
  });

  describe('the priority box', () => {
    it('is silent in a game and speaks before the game', () => {
      setGame(MY_MOVE);
      const { unmount } = render(<PriorityIndicator />);
      expect(screen.getByRole('status')).toHaveAttribute('aria-live', 'off');
      unmount();

      setGame({ ...MY_MOVE, status: GameStatus.MULLIGAN }, []);
      render(<PriorityIndicator />);
      expect(screen.getByRole('status')).toHaveAttribute('aria-live', 'polite');
    });
  });

  describe('the game page', () => {
    function renderPage() {
      return render(
        <MemoryRouter initialEntries={[`/game/${GAME_ID}`]}>
          <Routes>
            <Route path="/game/:gameId" element={<GamePage />} />
          </Routes>
        </MemoryRouter>,
      );
    }

    it('says who the player waits for in one place', () => {
      setGame({ ...MY_MOVE, priorityPlayerId: OPPONENT }, []);
      renderPage();
      act(() => vi.advanceTimersByTime(ANNOUNCE_SETTLE_MS));

      expect(speakingRegionsWith('Waiting for Bob')).toHaveLength(1);
    });

    it('says what the player can do in one place', () => {
      setGame(MY_MOVE);
      renderPage();
      act(() => vi.advanceTimersByTime(ANNOUNCE_SETTLE_MS));

      expect(speakingRegionsWith('Your turn')).toHaveLength(1);
      expect(speakingRegionsWith('You have priority')).toHaveLength(0);
    });

    it('speaks a new game event from the log only', () => {
      setGame(MY_MOVE);
      renderPage();
      setGame({ ...MY_MOVE, actionCount: 8, recentEvents: [...(MY_MOVE.recentEvents ?? []), { sequence: 2, text: 'Bob cast Shock' }] });

      const speaking = speakingRegionsWith('Bob cast Shock');
      expect(speaking).toHaveLength(1);
      expect(speaking[0]).toHaveAttribute('role', 'log');
    });
  });
});
