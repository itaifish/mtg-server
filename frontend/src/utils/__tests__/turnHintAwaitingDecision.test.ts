import { describe, expect, it } from 'vitest';
import { GamePhase, GameStatus, LegalActionType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction } from '@/types/models';
import { turnHint } from '../turnHint';

const ME = 'alice';
const OPPONENT = 'bob';
const WAITING_FOR_BOB = 'Waiting for Bob to make a choice.';

const MY_PRIORITY = {
  gameId: 'g1',
  status: GameStatus.IN_PROGRESS,
  players: [
    { playerId: ME, name: 'Alice' },
    { playerId: OPPONENT, name: 'Bob' },
  ],
  activePlayerId: ME,
  priorityPlayerId: ME,
  phase: GamePhase.PRECOMBAT_MAIN,
  turnNumber: 5,
  actionCount: 140,
} as GetGameStateResponse;

const actions = (...types: LegalActionType[]): LegalAction[] => types.map((actionType) => ({ actionType }) as LegalAction);

describe('turnHint with the server naming who decides', () => {
  it('waits for the opponent the server names, whatever the legal actions are', () => {
    const state = { ...MY_PRIORITY, awaitingDecision: { playerId: OPPONENT, kind: 'YES_NO' as const } };
    expect(turnHint(state, ME, actions(LegalActionType.CONCEDE, LegalActionType.PASS_PRIORITY))).toBe(WAITING_FOR_BOB);
  });

  it('does not wait when the player is the one who decides', () => {
    const state = { ...MY_PRIORITY, awaitingDecision: { playerId: ME, kind: 'YES_NO' as const } };
    expect(turnHint(state, ME, actions(LegalActionType.CONCEDE, LegalActionType.PASS_PRIORITY))).not.toBe(WAITING_FOR_BOB);
  });
});
