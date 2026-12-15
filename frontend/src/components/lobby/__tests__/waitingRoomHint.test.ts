import { describe, expect, it } from 'vitest';
import { GameStatus } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import { waitingRoomHint } from '../WaitingRoom';

function player(playerId: string, ready: boolean) {
  return { playerId, name: playerId, lifeTotal: 20, ready, handSize: 0, librarySize: 0, poisonCounters: 0, mulliganCount: 0, hasKept: false, energy: 0 };
}

function stateWith(players: ReturnType<typeof player>[]): GetGameStateResponse {
  return { gameId: 'g1', status: GameStatus.WAITING_FOR_PLAYERS, players, turnNumber: 0, actionCount: 0 } as GetGameStateResponse;
}

describe('waitingRoomHint', () => {
  it('says the game is loading before the first poll', () => {
    expect(waitingRoomHint(null, 'p1')).toMatch(/loading/i);
  });

  it('asks for patience while the second seat is empty', () => {
    expect(waitingRoomHint(stateWith([player('p1', false)]), 'p1')).toMatch(/waiting for an opponent/i);
  });

  it('asks the player to press Ready once both seats are taken', () => {
    expect(waitingRoomHint(stateWith([player('p1', false), player('p2', false)]), 'p1')).toMatch(/press "i am ready"/i);
  });

  it('says who the game waits on after the player is ready', () => {
    expect(waitingRoomHint(stateWith([player('p1', true), player('p2', false)]), 'p1')).toMatch(/your opponent is ready/i);
  });
});
