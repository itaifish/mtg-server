import { describe, expect, it } from 'vitest';
import { listsSeveralControllers, targetChoiceLabel, targetWhereNote } from '../targetChoiceLabel';
import type { SpellTarget } from '@/types/actions';
import type { GetGameStateResponse, PermanentInfo } from '@/types/api';

const ALICE = 'alice';
const BOB = 'bob';
const MY_GUIDE = 1;
const BOB_CAT = 2;
const BOB_MOUNTAIN = 3;
const BOB_TAPPED_MOUNTAIN = 4;
const BOLT_ON_STACK = 5;
const MY_DEAD_ARCHON = 6;
const BOB_DEAD_FROG = 7;
const EXILED_SOLITUDE = 8;
const UNKNOWN_OBJECT = 99;

function permanent(objectId: number, name: string, controller: string, tapped = false): PermanentInfo {
  return { objectId, name, controller, owner: controller, cardTypes: ['Creature'], tapped } as unknown as PermanentInfo;
}

const STATE = {
  players: [
    { playerId: ALICE, name: 'Alice' },
    { playerId: BOB, name: 'Bob' },
  ],
  battlefield: [
    permanent(MY_GUIDE, 'Goblin Guide', ALICE),
    permanent(BOB_CAT, 'Cat Warrior', BOB),
    permanent(BOB_MOUNTAIN, 'Mountain', BOB),
    permanent(BOB_TAPPED_MOUNTAIN, 'Mountain', BOB, true),
  ],
  stack: [{ objectId: BOLT_ON_STACK, name: 'Lightning Bolt', controller: BOB }],
  graveyards: [
    { playerId: ALICE, cards: [{ objectId: MY_DEAD_ARCHON, name: 'Archon of Cruelty' }] },
    { playerId: BOB, cards: [{ objectId: BOB_DEAD_FROG, name: 'Psychic Frog' }] },
  ],
  exile: [{ objectId: EXILED_SOLITUDE, name: 'Solitude' }],
} as unknown as GetGameStateResponse;

const player = (playerId: string): SpellTarget => ({ player: { playerId } });
const object = (objectId: number): SpellTarget => ({ object: { objectId } });

describe('targetChoiceLabel', () => {
  it('says which player is you and which is the opponent', () => {
    expect(targetChoiceLabel(player(ALICE), STATE, ALICE)).toBe('Alice (you)');
    expect(targetChoiceLabel(player(BOB), STATE, ALICE)).toBe('Bob (opponent)');
  });

  it('keeps the bare name of a player for a viewer with no seat', () => {
    expect(targetChoiceLabel(player(BOB), STATE, null)).toBe('Bob');
  });

  it('says whose a permanent is', () => {
    expect(targetChoiceLabel(object(MY_GUIDE), STATE, ALICE)).toBe('Goblin Guide (yours)');
    expect(targetChoiceLabel(object(BOB_CAT), STATE, ALICE)).toBe("Cat Warrior (Bob's)");
  });

  it('leaves the controller out when the caller says the list has one controller', () => {
    expect(targetChoiceLabel(object(BOB_CAT), STATE, ALICE, false)).toBe('Cat Warrior');
  });

  it('tells two permanents of one name and one controller apart by whether they are tapped', () => {
    expect(targetChoiceLabel(object(BOB_MOUNTAIN), STATE, ALICE, false)).toBe('Mountain (untapped)');
    expect(targetChoiceLabel(object(BOB_TAPPED_MOUNTAIN), STATE, ALICE)).toBe("Mountain (Bob's, tapped)");
  });

  it('names the graveyard and exile of a card that is not on the table', () => {
    expect(targetChoiceLabel(object(MY_DEAD_ARCHON), STATE, ALICE, false)).toBe('Archon of Cruelty (in your graveyard)');
    expect(targetChoiceLabel(object(BOB_DEAD_FROG), STATE, ALICE)).toBe("Psychic Frog (in Bob's graveyard)");
    expect(targetChoiceLabel(object(EXILED_SOLITUDE), STATE, ALICE)).toBe('Solitude (in exile)');
  });

  it('keeps the bare name of a spell on the stack', () => {
    expect(targetChoiceLabel(object(BOLT_ON_STACK), STATE, ALICE)).toBe('Lightning Bolt');
  });

  it('numbers an object the state does not hold', () => {
    expect(targetChoiceLabel(object(UNKNOWN_OBJECT), STATE, ALICE)).toBe(`Object #${UNKNOWN_OBJECT}`);
  });
});

describe('targetWhereNote', () => {
  it('says a spell is on the stack', () => {
    expect(targetWhereNote(object(BOLT_ON_STACK), STATE, ALICE)).toBe('on the stack');
  });

  it('has no note for an object the state does not hold', () => {
    expect(targetWhereNote(object(UNKNOWN_OBJECT), STATE, ALICE)).toBeUndefined();
  });
});

describe('listsSeveralControllers', () => {
  it('is true when the permanents of two players are listed', () => {
    expect(listsSeveralControllers([player(BOB), object(MY_GUIDE), object(BOB_CAT)], STATE)).toBe(true);
  });

  it('is false for the permanents of one player, with or without players and cards in other zones', () => {
    expect(listsSeveralControllers([player(ALICE), player(BOB), object(BOB_CAT), object(MY_DEAD_ARCHON)], STATE)).toBe(false);
  });
});
