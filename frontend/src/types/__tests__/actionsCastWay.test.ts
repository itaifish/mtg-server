import { describe, expect, it } from 'vitest';
import { createCastSpell } from '../actions';
import { CastWay } from '../enums';

const PHOENIX = 13;
const CREATURE = 22;

describe('createCastSpell cast way', () => {
  it('sends the chosen way with the cast', () => {
    const targets = [{ object: { objectId: CREATURE } }];
    expect(createCastSpell(PHOENIX, [], targets, undefined, undefined, CastWay.BESTOW)).toEqual({
      castSpell: { objectId: PHOENIX, manaPayment: [], targets, castWay: CastWay.BESTOW },
    });
  });

  it('leaves the way out when the player chose none, so the server asks', () => {
    expect(createCastSpell(PHOENIX, [])).not.toHaveProperty('castSpell.castWay', expect.anything());
  });
});
