import { describe, expect, it } from 'vitest';
import { playOptions } from '../playOptions';
import { LegalActionType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction } from '@/types/models';
import { IN_GAME, ME } from './gameA11yFixtures';

const livingEnd = (objectId: number) => ({
  objectId, name: 'Living End', oracleId: 'living-end', manaCost: [], manaValue: 3, cardTypes: ['Sorcery'],
});
const suspend = (objectId: number): LegalAction => ({
  actionType: LegalActionType.ACTIVATE_ABILITY,
  objectId,
  abilityIndex: 0,
  description: '{2}{B}{B}, Exile this card: Suspend this card with three time counters on it',
  manaCost: ['{2}', '{B}', '{B}'],
});

describe('playOptions for abilities of cards in hand', () => {
  it('shares one button between two copies, with the keyword as the verb', () => {
    const state: GetGameStateResponse = { ...IN_GAME, hand: [livingEnd(141), livingEnd(142)] };

    const options = playOptions(state, [suspend(141), suspend(142)], ME);

    expect(options).toHaveLength(1);
    expect(options[0]).toMatchObject({ label: 'Suspend Living End', copies: 2 });
  });
});
