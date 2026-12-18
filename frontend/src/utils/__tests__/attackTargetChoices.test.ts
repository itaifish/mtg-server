import { describe, expect, it } from 'vitest';
import { attackTargetChoices } from '../attackTargetChoices';
import type { PermanentInfo } from '@/types/api';
import type { PlayerInfo } from '@/types/models';

const players: PlayerInfo[] = [
  { playerId: 'p1', name: 'Alice', lifeTotal: 20, ready: true, handSize: 7, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 },
  { playerId: 'p2', name: 'Bob', lifeTotal: 20, ready: true, handSize: 7, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 },
];

const teferi: PermanentInfo = {
  objectId: 9, name: 'Teferi, Time Raveler', oracleId: 'o9', controller: 'p2', owner: 'p2',
  cardTypes: ['Planeswalker'], subtypes: ['Teferi'], tapped: false, summoningSick: false,
  damageMarked: 0, counters: [], keywords: [], loyalty: 4,
};

describe('attackTargetChoices', () => {
  it('names the player when there is no planeswalker', () => {
    expect(attackTargetChoices([{ playerId: 'p2' }], players, [])).toEqual([
      { key: 'player:p2', label: 'Bob', target: { playerId: 'p2' } },
    ]);
  });

  it('names the planeswalker and its controller', () => {
    const target = { playerId: 'p2', planeswalkerId: 9 };
    expect(attackTargetChoices([target], players, [teferi])).toEqual([
      { key: 'planeswalker:9', label: "Teferi, Time Raveler (Bob's planeswalker, loyalty 4)", target },
    ]);
  });

  it('keeps both entries when the server offers the player and their planeswalker', () => {
    const player = { playerId: 'p2' };
    const walker = { playerId: 'p2', planeswalkerId: 9 };
    expect(attackTargetChoices([player, walker], players, [teferi]).map((choice) => choice.key)).toEqual([
      'player:p2',
      'planeswalker:9',
    ]);
  });
});
