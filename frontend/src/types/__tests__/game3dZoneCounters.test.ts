import { describe, expect, it } from 'vitest';
import { mapGameStateToZones } from '../game3d';
import type { CardInfo, CounterInfo, GetGameStateResponse } from '../api';
import { GameStatus } from '../enums';

const TIME_COUNTERS: CounterInfo = { counterType: 'Named("time")', count: 3, kind: 'NAMED', label: 'time' };
const NO_COUNTERS: CounterInfo = { counterType: 'Named("charge")', count: 0, kind: 'NAMED', label: 'charge' };
const BLOOM: CardInfo = {
  objectId: 7,
  name: 'Lotus Bloom',
  oracleId: 'bloom',
  cardTypes: ['Artifact'],
  manaValue: 0,
  counters: [TIME_COUNTERS, NO_COUNTERS],
};

function state(zone: Partial<GetGameStateResponse>): GetGameStateResponse {
  return { gameId: 'g1', status: GameStatus.IN_PROGRESS, players: [], turnNumber: 1, actionCount: 0, ...zone };
}

describe('mapGameStateToZones counters outside the battlefield', () => {
  it('keeps the counters on a card in exile and drops an empty count', () => {
    const zones = mapGameStateToZones(state({ exile: [BLOOM] }));

    expect(zones.exile[0].counters).toEqual([TIME_COUNTERS]);
  });

  it('keeps the counters on a card in a graveyard', () => {
    const zones = mapGameStateToZones(state({ graveyards: [{ playerId: 'p1', cards: [BLOOM] }] }), 'p1');

    expect(zones.myGraveyard[0].counters).toEqual([TIME_COUNTERS]);
  });

  it('leaves counters out for a card that has none', () => {
    const zones = mapGameStateToZones(state({ exile: [{ ...BLOOM, counters: undefined }] }));

    expect(zones.exile[0].counters).toBeUndefined();
  });
});
