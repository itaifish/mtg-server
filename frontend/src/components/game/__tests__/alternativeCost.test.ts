import { describe, expect, it } from 'vitest';
import { alternativeCostOf } from '../alternativeCost';
import { CastWay, LegalActionType } from '@/types/enums';
import type { LegalAction } from '@/types/models';

const PHOENIX = 7;
const OTHER_CARD = 8;
const BESTOW_COST = ['{R}'];
const DASH_COST = ['{2}', '{R}'];

const CAST_PHOENIX: LegalAction = {
  actionType: LegalActionType.CAST_SPELL,
  objectId: PHOENIX,
  manaCost: ['{1}', '{R}'],
  alternativeCosts: [
    { castWay: CastWay.DASH, manaCost: DASH_COST },
    { castWay: CastWay.BESTOW, manaCost: BESTOW_COST },
  ],
};

describe('alternativeCostOf', () => {
  it('reads the cost of the way from the cast action of the card', () => {
    expect(alternativeCostOf([CAST_PHOENIX], PHOENIX, CastWay.BESTOW)).toEqual(BESTOW_COST);
    expect(alternativeCostOf([CAST_PHOENIX], PHOENIX, CastWay.DASH)).toEqual(DASH_COST);
  });

  it('keeps a cost with no mana', () => {
    const pitch: LegalAction = { ...CAST_PHOENIX, alternativeCosts: [{ castWay: CastWay.PITCH, manaCost: [] }] };
    expect(alternativeCostOf([pitch], PHOENIX, CastWay.PITCH)).toEqual([]);
  });

  it('is undefined for a way the action does not list', () => {
    expect(alternativeCostOf([CAST_PHOENIX], PHOENIX, CastWay.ESCAPE)).toBeUndefined();
    expect(alternativeCostOf([{ ...CAST_PHOENIX, alternativeCosts: undefined }], PHOENIX, CastWay.BESTOW)).toBeUndefined();
  });

  it('ignores the actions of other cards and other action types', () => {
    const activate: LegalAction = { ...CAST_PHOENIX, actionType: LegalActionType.ACTIVATE_ABILITY };
    expect(alternativeCostOf([activate], PHOENIX, CastWay.BESTOW)).toBeUndefined();
    expect(alternativeCostOf([CAST_PHOENIX], OTHER_CARD, CastWay.BESTOW)).toBeUndefined();
    expect(alternativeCostOf([CAST_PHOENIX], undefined, CastWay.BESTOW)).toBeUndefined();
  });
});
