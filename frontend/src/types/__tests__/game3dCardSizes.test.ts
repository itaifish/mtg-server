import { describe, expect, it } from 'vitest';
import { mapGameStateToZones } from '../game3d';
import type { CardInfo, GetGameStateResponse, StackEntryInfo } from '../api';
import { GameStatus } from '../enums';

function state(hand: CardInfo[], stack: StackEntryInfo[]): GetGameStateResponse {
  return {
    gameId: 'g1',
    status: GameStatus.IN_PROGRESS,
    players: [],
    turnNumber: 1,
    actionCount: 0,
    hand,
    stack,
  };
}

describe('mapGameStateToZones card sizes', () => {
  it('takes the power and toughness of a card in hand from the server', () => {
    const kavu: CardInfo = {
      objectId: 1,
      name: 'Territorial Kavu',
      oracleId: 'kavu',
      cardTypes: ['Creature'],
      manaCost: ['{1}', '{R}'],
      manaValue: 2,
      effectivePower: 5,
      effectiveToughness: 5,
    };

    const zones = mapGameStateToZones(state([kavu], []));

    expect(zones.hand[0].power).toBe(5);
    expect(zones.hand[0].toughness).toBe(5);
  });

  it('takes the power and toughness of a spell on the stack from the server', () => {
    const spell: StackEntryInfo = {
      name: 'Territorial Kavu',
      controller: 'p1',
      objectId: 1,
      oracleId: 'kavu',
      targets: [],
      effectivePower: 4,
      effectiveToughness: 6,
    };

    const zones = mapGameStateToZones(state([], [spell]));

    expect(zones.stack[0].power).toBe(4);
    expect(zones.stack[0].toughness).toBe(6);
  });

  it('leaves them undefined when the server does not send them', () => {
    const bolt: CardInfo = {
      objectId: 2,
      name: 'Lightning Bolt',
      oracleId: 'bolt',
      cardTypes: ['Instant'],
      manaCost: ['{R}'],
      manaValue: 1,
    };

    const zones = mapGameStateToZones(state([bolt], []));

    expect(zones.hand[0].power).toBeUndefined();
    expect(zones.hand[0].toughness).toBeUndefined();
  });
});
