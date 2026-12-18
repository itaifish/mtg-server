import { describe, expect, it } from 'vitest';
import { choiceNotes } from './choiceNotes';
import type { SpellTarget } from '@/types/actions';
import type { GetGameStateResponse } from '@/types/api';

const ALICE = 'alice';
const BOB = 'bob';
const MY_GUIDE = 1;
const MY_MOUNTAIN = 2;
const BOB_MOUNTAIN = 3;
const BOLT_ON_STACK = 4;
const MY_DEAD_PUSH = 5;
const MY_DEAD_SCOUR = 6;
const HAND_CARD = 7;

const STATE = {
  players: [
    { playerId: ALICE, name: 'Alice' },
    { playerId: BOB, name: 'Bob' },
  ],
  battlefield: [
    { objectId: MY_GUIDE, name: 'Goblin Guide', controller: ALICE },
    { objectId: MY_MOUNTAIN, name: 'Mountain', controller: ALICE },
    { objectId: BOB_MOUNTAIN, name: 'Mountain', controller: BOB },
  ],
  stack: [{ objectId: BOLT_ON_STACK, name: 'Lightning Bolt', controller: BOB }],
  graveyards: [{
    playerId: ALICE,
    cards: [{ objectId: MY_DEAD_PUSH, name: 'Fatal Push' }, { objectId: MY_DEAD_SCOUR, name: 'Thought Scour' }],
  }],
  hand: [{ objectId: HAND_CARD, name: 'Persist' }],
} as unknown as GetGameStateResponse;

const player = (playerId: string): SpellTarget => ({ player: { playerId } });
const object = (objectId: number): SpellTarget => ({ object: { objectId } });

describe('choiceNotes', () => {
  it('says whose each source is when Deflecting Palm lists both sides and the stack', () => {
    const sources = [object(MY_GUIDE), object(MY_MOUNTAIN), object(BOB_MOUNTAIN), object(BOLT_ON_STACK)];

    expect(choiceNotes(sources, STATE, ALICE)).toEqual(['yours', 'yours', "Bob's", 'on the stack']);
  });

  it('marks the players and keeps the notes of the permanents of the opponent', () => {
    expect(choiceNotes([player(ALICE), player(BOB), object(BOB_MOUNTAIN)], STATE, ALICE))
      .toEqual(['you', 'opponent', "Bob's"]);
  });

  it('puts no note on cards that are all in the graveyard of the player', () => {
    expect(choiceNotes([object(MY_DEAD_PUSH), object(MY_DEAD_SCOUR)], STATE, ALICE)).toEqual([undefined, undefined]);
  });

  it('puts no note on permanents that are all the player\'s, and still marks a player', () => {
    expect(choiceNotes([player(BOB), object(MY_GUIDE), object(MY_MOUNTAIN)], STATE, ALICE))
      .toEqual(['opponent', undefined, undefined]);
  });

  it('has no note for a card in the hand', () => {
    expect(choiceNotes([object(HAND_CARD)], STATE, ALICE)).toEqual([undefined]);
  });

  it('has no notes without a game state', () => {
    expect(choiceNotes([player(BOB), object(MY_GUIDE)], null, ALICE)).toEqual([undefined, undefined]);
  });
});
