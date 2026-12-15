import { describe, it, expect, beforeEach } from 'vitest';
import { useGameStore } from '../gameStore';
import { useUiStore } from '../uiStore';
import type { GetGameStateResponse } from '../../types/api';
import { AutoPassMode, GamePhase, GameStatus, LegalActionType } from '../../types/enums';

function gameStateIn(phase: GamePhase): GetGameStateResponse {
  return {
    gameId: 'g1',
    status: GameStatus.IN_PROGRESS,
    players: [],
    turnNumber: 1,
    actionCount: 0,
    phase,
  };
}

describe('auto-pass indicator follows the game store', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    useUiStore.getState().reset();
  });

  it('ends when the game reaches the stop phase', () => {
    useUiStore.getState().setAutoPassMode(AutoPassMode.UNTIL_PHASE, GamePhase.END_STEP);

    useGameStore.setState({ gameState: gameStateIn(GamePhase.END_STEP) });

    expect(useUiStore.getState().autoPassMode).toBe(AutoPassMode.NONE);
    expect(useUiStore.getState().autoPassStopAtPhase).toBeNull();
    expect(useUiStore.getState().autoPassPriority).toBe(false);
  });

  it('continues while the game is in an earlier phase', () => {
    useUiStore.getState().setAutoPassMode(AutoPassMode.UNTIL_PHASE, GamePhase.END_STEP);

    useGameStore.setState({ gameState: gameStateIn(GamePhase.DECLARE_ATTACKERS) });

    expect(useUiStore.getState().autoPassMode).toBe(AutoPassMode.UNTIL_PHASE);
    expect(useUiStore.getState().autoPassStopAtPhase).toBe(GamePhase.END_STEP);
  });

  it('ends when the server offers a real decision', () => {
    useUiStore.getState().setAutoPassMode(AutoPassMode.UNTIL_STACK_OR_TURN);

    useGameStore.setState({
      legalActions: [
        { actionType: LegalActionType.PASS_PRIORITY },
        { actionType: LegalActionType.PLAY_LAND, objectId: 3 },
      ],
    });

    expect(useUiStore.getState().autoPassMode).toBe(AutoPassMode.NONE);
  });

  it('continues when the only actions are pass and concede', () => {
    useUiStore.getState().setAutoPassMode(AutoPassMode.UNTIL_STACK_OR_TURN);

    useGameStore.setState({
      legalActions: [
        { actionType: LegalActionType.PASS_PRIORITY },
        { actionType: LegalActionType.CONCEDE },
      ],
    });

    expect(useUiStore.getState().autoPassMode).toBe(AutoPassMode.UNTIL_STACK_OR_TURN);
  });

  it('ignores game store changes that are not new game data', () => {
    useGameStore.setState({
      gameState: gameStateIn(GamePhase.END_STEP),
      legalActions: [{ actionType: LegalActionType.PLAY_LAND, objectId: 3 }],
    });
    useUiStore.getState().setAutoPassMode(AutoPassMode.UNTIL_PHASE, GamePhase.END_STEP);

    useGameStore.setState({ isLoading: true });
    useGameStore.setState({ error: 'offline' });

    expect(useUiStore.getState().autoPassMode).toBe(AutoPassMode.UNTIL_PHASE);
  });

  it('leaves the ui store alone when auto-pass is off', () => {
    const before = useUiStore.getState();

    useGameStore.setState({
      gameState: gameStateIn(GamePhase.END_STEP),
      legalActions: [{ actionType: LegalActionType.PLAY_LAND, objectId: 3 }],
    });

    expect(useUiStore.getState()).toBe(before);
  });
});
