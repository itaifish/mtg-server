import { describe, expect, it } from 'vitest';
import type { SpellTarget } from '@/types/actions';
import type { TargetCost } from '@/types/models';
import { costForTargets } from '../targeting';

const FULL_COST = ['{2}', '{U}'];
const LOWER_COST = ['{0}', '{U}'];
const LOWEST_COST = ['{0}', '{0}'];
const BLUE_SPELL: SpellTarget = { object: { objectId: 51 } };
const WHITE_SPELL: SpellTarget = { object: { objectId: 52 } };
const PLAYER: SpellTarget = { player: { playerId: 'p2' } };
const BLUE_SPELL_COST: TargetCost = { targets: [BLUE_SPELL], manaCost: LOWER_COST };
const PLAYER_COST: TargetCost = { targets: [PLAYER], manaCost: LOWEST_COST };

describe('costForTargets', () => {
  it('is the listed cost when no target is chosen', () => {
    expect(costForTargets(FULL_COST, [BLUE_SPELL_COST], [])).toEqual(FULL_COST);
  });

  it('is the listed cost when no chosen target gives another cost', () => {
    expect(costForTargets(FULL_COST, [BLUE_SPELL_COST], [WHITE_SPELL])).toEqual(FULL_COST);
  });

  it('is the cost of an entry when one chosen target is in it', () => {
    expect(costForTargets(FULL_COST, [BLUE_SPELL_COST], [WHITE_SPELL, BLUE_SPELL])).toEqual(LOWER_COST);
  });

  it('matches a player target by its player', () => {
    expect(costForTargets(FULL_COST, [BLUE_SPELL_COST, PLAYER_COST], [PLAYER])).toEqual(LOWEST_COST);
  });

  it('takes the first entry when two entries have a chosen target', () => {
    expect(costForTargets(FULL_COST, [BLUE_SPELL_COST, PLAYER_COST], [PLAYER, BLUE_SPELL])).toEqual(LOWER_COST);
  });

  it('is the listed cost when the action lists no other costs', () => {
    expect(costForTargets(FULL_COST, [], [BLUE_SPELL])).toEqual(FULL_COST);
  });
});
