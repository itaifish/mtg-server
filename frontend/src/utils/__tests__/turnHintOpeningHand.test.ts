import { describe, expect, it } from 'vitest';
import { GamePhase, GameStatus, LegalActionType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction } from '@/types/models';
import { OPENING_HAND_HINT, turnHint } from '../turnHint';

const ME = 'bob';
const STARTING_PLAYER = 'alice';
const LEYLINE = 47;

const BEFORE_FIRST_TURN = {
  gameId: 'g1',
  status: GameStatus.IN_PROGRESS,
  players: [
    { playerId: STARTING_PLAYER, name: 'Alice' },
    { playerId: ME, name: 'Bob' },
  ],
  activePlayerId: STARTING_PLAYER,
  priorityPlayerId: STARTING_PLAYER,
  phase: GamePhase.UNTAP,
  turnNumber: 1,
  actionCount: 1,
} as GetGameStateResponse;

const REVEAL: LegalAction = { actionType: LegalActionType.REVEAL_OPENING_HAND, objectId: LEYLINE };

describe('turnHint before the first turn', () => {
  it('points at the opening-hand card instead of saying there is nothing to play', () => {
    expect(turnHint(BEFORE_FIRST_TURN, ME, [REVEAL])).toBe(OPENING_HAND_HINT);
  });

  it('says the same to the starting player, who holds priority', () => {
    const pass: LegalAction = { actionType: LegalActionType.PASS_PRIORITY };
    expect(turnHint({ ...BEFORE_FIRST_TURN, priorityPlayerId: ME }, ME, [pass, REVEAL])).toBe(OPENING_HAND_HINT);
  });

  it('goes back to the usual hint once no opening-hand action is left', () => {
    expect(turnHint(BEFORE_FIRST_TURN, ME, [])).toBe("Alice's turn: untap step. Waiting for Alice to act.");
  });
});
