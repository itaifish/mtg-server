import { describe, expect, it } from 'vitest';
import { blockableAttackers, minimumBlockersFor, shortBlocks } from '../blockOptions';
import type { BlockOption } from '@/types/models';

const BEAR = { objectId: 1, keywords: [] };
const OWL = { objectId: 2, keywords: ['Flying'] };
const FLIER = { objectId: 10, keywords: ['Flying'] };
const GOBLIN = { objectId: 11, keywords: [] };
const MENACE = { objectId: 12, keywords: ['Menace'] };
const MENACE_MINIMUM = 2;

describe('blockableAttackers with the server list', () => {
  it('offers exactly the attackers whose list holds the blocker', () => {
    const options: BlockOption[] = [
      { attackerId: FLIER.objectId, blockerIds: [BEAR.objectId], minimumBlockers: 1 },
      { attackerId: GOBLIN.objectId, blockerIds: [OWL.objectId], minimumBlockers: 1 },
    ];
    expect(blockableAttackers(BEAR, [FLIER, GOBLIN], options)).toEqual([FLIER]);
    expect(blockableAttackers(OWL, [FLIER, GOBLIN], options)).toEqual([GOBLIN]);
  });

  it('leaves out an attacker the server does not list', () => {
    expect(blockableAttackers(BEAR, [GOBLIN], [])).toEqual([]);
  });

  it('leaves out a menace attacker when only one creature can block it', () => {
    const options: BlockOption[] = [{ attackerId: MENACE.objectId, blockerIds: [BEAR.objectId], minimumBlockers: MENACE_MINIMUM }];
    expect(blockableAttackers(BEAR, [MENACE], options)).toEqual([]);
  });

  it('offers a menace attacker when two creatures can block it', () => {
    const options: BlockOption[] = [{ attackerId: MENACE.objectId, blockerIds: [BEAR.objectId, OWL.objectId], minimumBlockers: MENACE_MINIMUM }];
    expect(blockableAttackers(BEAR, [MENACE], options)).toEqual([MENACE]);
  });
});

describe('blockableAttackers without the server list', () => {
  it('falls back to the flying and reach rules', () => {
    expect(blockableAttackers(BEAR, [FLIER, GOBLIN], undefined)).toEqual([GOBLIN]);
    expect(blockableAttackers(OWL, [FLIER, GOBLIN], undefined)).toEqual([FLIER, GOBLIN]);
  });
});

describe('minimumBlockersFor', () => {
  it('reads the server minimum and is one otherwise', () => {
    const options: BlockOption[] = [{ attackerId: MENACE.objectId, blockerIds: [], minimumBlockers: MENACE_MINIMUM }];
    expect(minimumBlockersFor(MENACE.objectId, options)).toBe(MENACE_MINIMUM);
    expect(minimumBlockersFor(GOBLIN.objectId, options)).toBe(1);
    expect(minimumBlockersFor(MENACE.objectId, undefined)).toBe(1);
  });
});

describe('shortBlocks', () => {
  const options: BlockOption[] = [
    { attackerId: MENACE.objectId, blockerIds: [BEAR.objectId, OWL.objectId], minimumBlockers: MENACE_MINIMUM },
    { attackerId: GOBLIN.objectId, blockerIds: [BEAR.objectId, OWL.objectId], minimumBlockers: 1 },
  ];

  it('names a menace attacker blocked by one creature', () => {
    expect(shortBlocks([{ objectId: BEAR.objectId, blockingId: MENACE.objectId }], options)).toEqual([
      { attackerId: MENACE.objectId, blockerCount: 1, minimumBlockers: MENACE_MINIMUM },
    ]);
  });

  it('accepts no block, enough blockers, and a single block on a plain attacker', () => {
    expect(shortBlocks([], options)).toEqual([]);
    expect(shortBlocks([
      { objectId: BEAR.objectId, blockingId: MENACE.objectId },
      { objectId: OWL.objectId, blockingId: MENACE.objectId },
    ], options)).toEqual([]);
    expect(shortBlocks([{ objectId: BEAR.objectId, blockingId: GOBLIN.objectId }], options)).toEqual([]);
  });

  it('checks nothing without the server list', () => {
    expect(shortBlocks([{ objectId: BEAR.objectId, blockingId: MENACE.objectId }], undefined)).toEqual([]);
  });
});
