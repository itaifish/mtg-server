import { describe, expect, it } from 'vitest';
import { GamePhase, GameStatus, LegalActionType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction } from '@/types/models';
import { turnHint } from '../turnHint';

const ME = 'alice';
const OPPONENT = 'bob';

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

describe('turnHint while the opponent answers a question', () => {
  it('says the game waits for the choice when the player can only concede', () => {
    expect(turnHint(MY_PRIORITY, ME, actions(LegalActionType.CONCEDE)))
      .toBe('Your turn: main phase. Waiting for Bob to make a choice.');
  });

  it('names the turn of the opponent the same way', () => {
    expect(turnHint({ ...MY_PRIORITY, activePlayerId: OPPONENT }, ME, actions(LegalActionType.CONCEDE)))
      .toBe("Bob's turn: main phase. Waiting for Bob to make a choice.");
  });

  it('still tells a player who can pass to pass', () => {
    expect(turnHint(MY_PRIORITY, ME, actions(LegalActionType.CONCEDE, LegalActionType.PASS_PRIORITY)))
      .toBe('Your turn: main phase. You have nothing to play right now. Pass to move on.');
  });

  it('does not guess before the legal actions have loaded', () => {
    expect(turnHint(MY_PRIORITY, ME, []))
      .toBe('Your turn: main phase. You have nothing to play right now. Pass to move on.');
  });
});
