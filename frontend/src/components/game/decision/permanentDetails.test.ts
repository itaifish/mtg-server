import { describe, expect, it } from 'vitest';
import type { SpellTarget } from '@/types/actions';
import type { CounterInfo, GetGameStateResponse } from '@/types/api';
import { choiceNotes } from './choiceNotes';
import { permanentDetails } from './permanentDetails';

const ALICE = 'alice';
const BOB = 'bob';
const UNTAPPED_BEARS = 1;
const TAPPED_BEARS = 2;
const ALICE_BEARS = 3;
const ARCHON = 4;
const GRAVEYARD_BEARS = 5;

const PLUS_ONE: CounterInfo = { counterType: 'P1P1', kind: 'POWER_TOUGHNESS', label: '+1/+1', count: 1, powerDelta: 1, toughnessDelta: 1 };

const bears = (objectId: number, controller: string, tapped: boolean, extra = {}) => ({
  objectId,
  name: 'Grizzly Bears',
  controller,
  tapped,
  damageMarked: 0,
  counters: [],
  ...extra,
});

const STATE = {
  players: [
    { playerId: ALICE, name: 'Alice' },
    { playerId: BOB, name: 'Bob' },
  ],
  battlefield: [
    bears(UNTAPPED_BEARS, BOB, false),
    bears(TAPPED_BEARS, BOB, true, { counters: [PLUS_ONE], damageMarked: 1 }),
    bears(ALICE_BEARS, ALICE, false),
    { objectId: ARCHON, name: 'Archon of Cruelty', controller: BOB, tapped: false, damageMarked: 0, counters: [] },
  ],
  graveyards: [{ playerId: BOB, cards: [{ objectId: GRAVEYARD_BEARS, name: 'Grizzly Bears' }] }],
} as unknown as GetGameStateResponse;

const object = (objectId: number): SpellTarget => ({ object: { objectId } });

describe('permanentDetails', () => {
  it('tells apart two permanents of one player with the same name', () => {
    expect(permanentDetails([object(UNTAPPED_BEARS), object(TAPPED_BEARS)], STATE))
      .toEqual([['untapped'], ['tapped', '+1/+1', '1 damage']]);
  });

  it('adds nothing to a choice with a name no other choice of that player has', () => {
    expect(permanentDetails([object(UNTAPPED_BEARS), object(ARCHON)], STATE)).toEqual([[], []]);
  });

  it('adds nothing when the same names belong to different players', () => {
    expect(permanentDetails([object(UNTAPPED_BEARS), object(ALICE_BEARS)], STATE)).toEqual([[], []]);
  });

  it('adds nothing to a card that is not on the battlefield', () => {
    expect(permanentDetails([object(UNTAPPED_BEARS), object(GRAVEYARD_BEARS)], STATE)).toEqual([[], []]);
  });
});

describe('choiceNotes for two permanents of the same name', () => {
  it('puts the tapped state and counters on the notes the cards show', () => {
    expect(choiceNotes([object(UNTAPPED_BEARS), object(TAPPED_BEARS)], STATE, BOB))
      .toEqual(['untapped', 'tapped, +1/+1, 1 damage']);
  });

  it('keeps the controller first when the choices are not the viewer\'s', () => {
    expect(choiceNotes([object(UNTAPPED_BEARS), object(TAPPED_BEARS)], STATE, ALICE))
      .toEqual(["Bob's, untapped", "Bob's, tapped, +1/+1, 1 damage"]);
  });
});
