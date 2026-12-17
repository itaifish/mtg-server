import { describe, expect, it } from 'vitest';
import { targetLabel } from '../targeting';
import type { GetGameStateResponse, PermanentInfo } from '@/types/api';

const ALICE = 'alice';
const BOB = 'bob';
const ALICE_PLAINS = 1;
const BOB_PLAINS = 2;
const BOB_MOUNTAIN = 3;
const GOOSE = 4;
const OTHER_GOOSE = 5;

function land(objectId: number, name: string, controller: string): PermanentInfo {
  return { objectId, name, controller, owner: controller, cardTypes: ['Land'], tapped: false } as unknown as PermanentInfo;
}

const STATE = {
  players: [
    { playerId: ALICE, name: 'Alice' },
    { playerId: BOB, name: 'Bob' },
  ],
  battlefield: [land(ALICE_PLAINS, 'Plains', ALICE), land(BOB_PLAINS, 'Plains', BOB), land(BOB_MOUNTAIN, 'Mountain', BOB)],
} as unknown as GetGameStateResponse;

describe('targetLabel for permanents', () => {
  it('names the controller when both players control a permanent of that name', () => {
    expect(targetLabel({ object: { objectId: ALICE_PLAINS } }, STATE)).toBe('Plains (Alice)');
    expect(targetLabel({ object: { objectId: BOB_PLAINS } }, STATE)).toBe('Plains (Bob)');
  });

  it('tells apart two permanents of one player by whether they are tapped', () => {
    const geese = {
      ...STATE,
      battlefield: [{ ...land(GOOSE, 'Gilded Goose', BOB), tapped: true }, land(OTHER_GOOSE, 'Gilded Goose', BOB)],
    } as unknown as GetGameStateResponse;
    expect(targetLabel({ object: { objectId: GOOSE } }, geese)).toBe('Gilded Goose (tapped)');
    expect(targetLabel({ object: { objectId: OTHER_GOOSE } }, geese)).toBe('Gilded Goose (untapped)');
  });

  it('keeps the bare name when only one player controls a permanent of that name', () => {
    expect(targetLabel({ object: { objectId: BOB_MOUNTAIN } }, STATE)).toBe('Mountain');
  });
});
