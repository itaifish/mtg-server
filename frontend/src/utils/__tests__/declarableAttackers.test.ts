import { describe, expect, it } from 'vitest';
import type { PermanentInfo } from '@/types/api';
import { declarableAttackers } from '../declarableAttackers';

const ME = 'p1';
const OPPONENT = 'p2';
const BEARS = 10;
const WALL = 11;
const NEW_ELF = 12;
const TAPPED_BEARS = 13;
const FOREST = 14;
const THEIR_GOBLIN = 20;

function permanent(objectId: number, controller: string, overrides: Partial<PermanentInfo> = {}): PermanentInfo {
  return {
    objectId, name: `Card ${objectId}`, oracleId: `oracle-${objectId}`, controller, owner: controller,
    cardTypes: ['Creature'], subtypes: [], tapped: false, summoningSick: false, damageMarked: 0,
    counters: [], keywords: [], power: 2, toughness: 2,
    ...overrides,
  };
}

const BATTLEFIELD = [
  permanent(BEARS, ME),
  permanent(WALL, ME, { keywords: ['Defender'] }),
  permanent(NEW_ELF, ME, { summoningSick: true }),
  permanent(TAPPED_BEARS, ME, { tapped: true }),
  permanent(FOREST, ME, { cardTypes: ['Land'] }),
  permanent(THEIR_GOBLIN, OPPONENT),
];

const ids = (permanents: PermanentInfo[]) => permanents.map((card) => card.objectId);

describe('declarableAttackers', () => {
  it('gives the creatures the server lists, and not a creature with defender that it leaves out', () => {
    expect(ids(declarableAttackers(BATTLEFIELD, ME, [BEARS]))).toEqual([BEARS]);
  });

  it('trusts the list over what the creature looks like', () => {
    expect(ids(declarableAttackers(BATTLEFIELD, ME, [NEW_ELF, BEARS]))).toEqual([BEARS, NEW_ELF]);
  });

  it('gives no creature for an empty list', () => {
    expect(declarableAttackers(BATTLEFIELD, ME, [])).toEqual([]);
  });

  it('skips a listed creature that is not on the battlefield', () => {
    const missing = 99;

    expect(ids(declarableAttackers(BATTLEFIELD, ME, [missing, BEARS]))).toEqual([BEARS]);
  });

  it('falls back to the untapped creatures that are not summoning sick for a server that sends no list', () => {
    expect(ids(declarableAttackers(BATTLEFIELD, ME, undefined))).toEqual([BEARS, WALL]);
  });

  it('counts a hasty creature in the fallback', () => {
    const hasty = permanent(NEW_ELF, ME, { summoningSick: true, keywords: ['Haste'] });

    expect(ids(declarableAttackers([hasty], ME, undefined))).toEqual([NEW_ELF]);
  });
});
