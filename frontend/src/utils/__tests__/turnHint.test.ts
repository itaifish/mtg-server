import { describe, expect, it } from 'vitest';
import { GamePhase, GameStatus, LegalActionType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction } from '@/types/models';
import { PHASE_NAMES, turnHint } from '../turnHint';

const ME = 'alice';
const OPPONENT = 'bob';

function state(overrides: Partial<GetGameStateResponse> = {}): GetGameStateResponse {
  return {
    gameId: 'g1',
    status: GameStatus.IN_PROGRESS,
    players: [
      { playerId: ME, name: 'Alice' },
      { playerId: OPPONENT, name: 'Bob' },
    ],
    activePlayerId: ME,
    priorityPlayerId: ME,
    phase: GamePhase.PRECOMBAT_MAIN,
    turnNumber: 1,
    actionCount: 1,
    ...overrides,
  } as GetGameStateResponse;
}

function actions(...types: LegalActionType[]): LegalAction[] {
  return [LegalActionType.PASS_PRIORITY, ...types].map((actionType) => ({ actionType }) as LegalAction);
}

describe('turnHint', () => {
  it('lists what the player can do in the main phase', () => {
    expect(turnHint(state(), ME, actions(LegalActionType.PLAY_LAND, LegalActionType.CAST_SPELL)))
      .toBe('Your turn: main phase. You can play a land or cast spells. Pass when you are done.');
  });

  it('says who the game waits on', () => {
    expect(turnHint(state({ priorityPlayerId: OPPONENT }), ME, []))
      .toBe('Your turn: main phase. Waiting for Bob to act.');
  });

  it('explains how to skip attacking', () => {
    expect(turnHint(state(), ME, actions(LegalActionType.DECLARE_ATTACKERS))).toMatch(/choose which creatures attack/);
  });

  it('explains blocking on the opponent turn', () => {
    expect(turnHint(state({ activePlayerId: OPPONENT }), ME, actions(LegalActionType.DECLARE_BLOCKERS)))
      .toMatch(/^Bob is attacking/);
  });

  it('names the spell waiting to resolve', () => {
    const stack = [{ name: 'Lightning Bolt', controller: OPPONENT }];
    expect(turnHint(state({ stack }), ME, actions(LegalActionType.CAST_SPELL)))
      .toBe('Lightning Bolt is on the stack. You can cast spells in response, or pass to let it resolve.');
  });

  it('says when there is nothing to play', () => {
    expect(turnHint(state({ phase: GamePhase.END_STEP }), ME, actions())).toMatch(/nothing to play/);
  });

  it('points at a decision the player must answer', () => {
    const pendingDecision = { playerId: ME, prompt: 'Choose', decision: { yesNo: {} } } as GetGameStateResponse['pendingDecision'];
    expect(turnHint(state({ pendingDecision }), ME, [])).toMatch(/Answer the question/);
  });

  it('has a name for every phase', () => {
    for (const phase of Object.values(GamePhase)) expect(PHASE_NAMES[phase]).toBeTruthy();
  });
});
