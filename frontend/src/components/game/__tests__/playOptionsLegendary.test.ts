import { describe, expect, it } from 'vitest';
import { playOptions } from '../playOptions';
import { playPurposeOf, purposeCardNames } from '../castPurpose';
import { makeAffordabilityCheck } from '@/utils/affordability';
import { GameStatus, LegalActionType } from '@/types/enums';
import { ManaRestriction } from '@/types/models';
import type { LegalAction, ManaPoolInfo } from '@/types/models';
import type { GetGameStateResponse } from '@/types/api';
import type { CardOracle } from '../useCardOracle';

const PLAYER = 'p1';
const LEGENDARY_ID = 1;
const PLAIN_ID = 2;
const GREEN = ManaRestriction.LEGENDARY_SPELL;

const POOL: ManaPoolInfo = {
  white: { unrestricted: 0 },
  blue: { unrestricted: 0 },
  black: { unrestricted: 0 },
  red: { unrestricted: 0 },
  green: { unrestricted: 1, restricted: [{ amount: 1, restriction: GREEN }] },
  colorless: { unrestricted: 0 },
};

const LEGENDARY_ACTION: LegalAction = {
  actionType: LegalActionType.CAST_SPELL,
  objectId: LEGENDARY_ID,
  manaCost: ['{1}', '{G}'],
};
const PLAIN_ACTION: LegalAction = {
  actionType: LegalActionType.CAST_SPELL,
  objectId: PLAIN_ID,
  manaCost: ['{1}', '{G}'],
};

const STATE: GetGameStateResponse = {
  gameId: 'g1',
  status: GameStatus.IN_PROGRESS,
  players: [
    { playerId: PLAYER, name: 'Alice', lifeTotal: 20, ready: true, handSize: 2, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0, manaPool: POOL },
  ],
  turnNumber: 1,
  actionCount: 0,
  hand: [
    { objectId: LEGENDARY_ID, name: 'Kaito, Bane of Nightmares', oracleId: 'kaito', cardTypes: ['Creature'], manaCost: ['{1}', '{G}'], manaValue: 2 },
    { objectId: PLAIN_ID, name: 'Grizzly Bears', oracleId: 'bears', cardTypes: ['Creature'], manaCost: ['{1}', '{G}'], manaValue: 2 },
  ],
};

const ORACLES = new Map<string, CardOracle | null>([
  ['Kaito, Bane of Nightmares', { name: 'Kaito, Bane of Nightmares', typeLine: 'Legendary Planeswalker — Kaito', oracleText: '' }],
  ['Grizzly Bears', { name: 'Grizzly Bears', typeLine: 'Creature — Bear', oracleText: '' }],
]);

const purposeOf = playPurposeOf(STATE, ORACLES);
const ACTIONS = [LEGENDARY_ACTION, PLAIN_ACTION];

describe('Delighted Halfling mana and legendary spells', () => {
  it('counts the restricted colored mana for a legendary spell', () => {
    const check = makeAffordabilityCheck(POOL, ACTIONS, 20, purposeOf);

    expect(check(LEGENDARY_ACTION.manaCost!, LEGENDARY_ACTION)).toBe(true);
    expect(check(PLAIN_ACTION.manaCost!, PLAIN_ACTION)).toBe(false);
  });

  it('leaves both spells unaffordable when no purpose is known', () => {
    const check = makeAffordabilityCheck(POOL, ACTIONS, 20);

    expect(check(LEGENDARY_ACTION.manaCost!, LEGENDARY_ACTION)).toBe(false);
  });

  it('marks the legendary spell option affordable and the plain one not', () => {
    const options = playOptions(STATE, ACTIONS, PLAYER, purposeOf);

    expect(options.find((option) => option.action === LEGENDARY_ACTION)?.affordable).toBe(true);
    expect(options.find((option) => option.action === PLAIN_ACTION)?.affordable).toBe(false);
  });

  it('asks for the card text of each spell only while restricted mana is around', () => {
    expect(purposeCardNames(STATE, ACTIONS, PLAYER)).toEqual([
      'Grizzly Bears',
      'Kaito, Bane of Nightmares',
    ]);
    const noRestrictedMana: GetGameStateResponse = {
      ...STATE,
      players: [{ ...STATE.players[0], manaPool: { ...POOL, green: { unrestricted: 0 } } }],
    };
    expect(purposeCardNames(noRestrictedMana, ACTIONS, PLAYER)).toEqual([]);
  });
});
