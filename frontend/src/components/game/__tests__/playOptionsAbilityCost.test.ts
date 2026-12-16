import { describe, expect, it } from 'vitest';
import { LegalActionType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction } from '@/types/models';
import { IN_GAME, ME } from './gameA11yFixtures';
import { playOptions } from '../playOptions';

const NO_MANA = { unrestricted: 0 };
const EMPTY_POOL = {
  white: NO_MANA,
  blue: NO_MANA,
  black: NO_MANA,
  red: NO_MANA,
  green: NO_MANA,
  colorless: NO_MANA,
};

function gameWithHand(hand: GetGameStateResponse['hand']): GetGameStateResponse {
  return {
    ...IN_GAME,
    hand,
    players: IN_GAME.players.map((player) => (player.playerId === ME ? { ...player, manaPool: EMPTY_POOL } : player)),
  };
}

/** Street Wraith costs {3}{B}{B} to cast, and its cycling ability costs 2 life and no mana. */
const streetWraith = { objectId: 7, name: 'Street Wraith', oracleId: 'wraith', manaCost: ['{3}', '{B}', '{B}'], manaValue: 5, cardTypes: ['Creature'] };
const cycle: LegalAction = {
  actionType: LegalActionType.ACTIVATE_ABILITY,
  objectId: 7,
  abilityIndex: 0,
  description: 'Pay 2 life, Discard this card: Draw cards',
};

describe('playOptions for an activated ability', () => {
  it('does not read the card mana cost as the cost of the ability', () => {
    const options = playOptions(gameWithHand([streetWraith]), [cycle], ME);

    expect(options).toHaveLength(1);
    expect(options[0].affordable).toBe(true);
    expect(options[0].label).toBe('Use Street Wraith: Pay 2 life, Discard this card: Draw cards');
  });

  it('keeps the card mana cost on a spell', () => {
    const cast: LegalAction = { actionType: LegalActionType.CAST_SPELL, objectId: 7 };
    const options = playOptions(gameWithHand([streetWraith]), [cast], ME);

    expect(options[0].affordable).toBe(false);
  });
});
