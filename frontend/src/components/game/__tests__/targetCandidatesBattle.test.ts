import { describe, expect, it } from 'vitest';
import { TargetKind } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import { targetCandidates } from '../targetCandidates';

const OCELOT_ID = 1;
const BATTLE_ID = 2;
const MINE_ID = 3;

const STATE = {
  players: [{ playerId: 'alice', name: 'Alice' }, { playerId: 'bob', name: 'Bob' }],
  battlefield: [
    { objectId: OCELOT_ID, name: 'Ocelot Pride', cardTypes: ['Creature'] },
    { objectId: BATTLE_ID, name: 'Invasion of Tarkir', cardTypes: ['Battle'] },
    { objectId: MINE_ID, name: "Urza's Mine", cardTypes: ['Land'] },
  ],
  stack: [],
} as unknown as GetGameStateResponse;

const ANY_TARGET = [TargetKind.PLAYER, TargetKind.CREATURE, TargetKind.PLANESWALKER, TargetKind.BATTLE];

describe('targetCandidates with battles', () => {
  it('offers a battle for "any target", and not a land', () => {
    expect(targetCandidates(STATE, ANY_TARGET)).toEqual([
      { player: { playerId: 'alice' } },
      { player: { playerId: 'bob' } },
      { object: { objectId: OCELOT_ID } },
      { object: { objectId: BATTLE_ID } },
    ]);
  });

  it('offers only battles for a battle target', () => {
    expect(targetCandidates(STATE, [TargetKind.BATTLE])).toEqual([{ object: { objectId: BATTLE_ID } }]);
  });

  it('still offers every permanent for a permanent target', () => {
    expect(targetCandidates(STATE, [TargetKind.PERMANENT])).toHaveLength(STATE.battlefield!.length);
  });
});
