import { describe, expect, it } from 'vitest';
import { TargetKind } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import { targetCandidates } from '../targetCandidates';

const OCELOT_ID = 1;
const MINE_ID = 2;
const BOLT_ID = 3;

const STATE = {
  players: [{ playerId: 'alice', name: 'Alice' }, { playerId: 'bob', name: 'Bob' }],
  battlefield: [
    { objectId: OCELOT_ID, name: 'Ocelot Pride', cardTypes: ['Creature'] },
    { objectId: MINE_ID, name: "Urza's Mine", cardTypes: ['Land'] },
  ],
  stack: [{ objectId: BOLT_ID, name: 'Lightning Bolt', controller: 'alice' }],
} as unknown as GetGameStateResponse;

describe('targetCandidates', () => {
  it('offers players and creatures for "any target"', () => {
    expect(targetCandidates(STATE, [TargetKind.PLAYER, TargetKind.CREATURE, TargetKind.PLANESWALKER])).toEqual([
      { player: { playerId: 'alice' } },
      { player: { playerId: 'bob' } },
      { object: { objectId: OCELOT_ID } },
    ]);
  });

  it('offers every permanent for a permanent target', () => {
    expect(targetCandidates(STATE, [TargetKind.PERMANENT])).toHaveLength(2);
  });

  it('offers spells on the stack for a spell target', () => {
    expect(targetCandidates(STATE, [TargetKind.SPELL])).toEqual([{ object: { objectId: BOLT_ID } }]);
  });
});
