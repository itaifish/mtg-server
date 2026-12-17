import { describe, expect, it } from 'vitest';
import { LegalActionType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction } from '@/types/models';
import { BOLT, IN_GAME, ME } from './gameA11yFixtures';
import { playOptions } from '../playOptions';
import { colorlessPool, MAKE_CONSTRUCT, SAGA, tapForColorless, WASTES_A, WASTES_B } from './urzasSagaFixtures';

const NO_MANA: GetGameStateResponse = {
  ...IN_GAME,
  players: IN_GAME.players.map((player) => (player.playerId === ME ? { ...player, manaPool: colorlessPool(0) } : player)),
};

describe('playOptions for an ability that taps its source', () => {
  it("does not count the mana of Urza's Saga toward its {2}, {T} ability", () => {
    const actions = [tapForColorless(SAGA), tapForColorless(WASTES_A), MAKE_CONSTRUCT];

    expect(playOptions(NO_MANA, actions, ME)[0].affordable).toBe(false);
  });

  it('finds the ability affordable with two other lands', () => {
    const actions = [tapForColorless(SAGA), tapForColorless(WASTES_A), tapForColorless(WASTES_B), MAKE_CONSTRUCT];

    expect(playOptions(NO_MANA, actions, ME)[0].affordable).toBe(true);
  });

  it('still counts the mana of the source toward a spell', () => {
    const cast: LegalAction = { actionType: LegalActionType.CAST_SPELL, objectId: BOLT, manaCost: ['{2}'] };
    const actions = [tapForColorless(SAGA), tapForColorless(WASTES_A), cast];

    expect(playOptions(NO_MANA, actions, ME)[0].affordable).toBe(true);
  });
});
