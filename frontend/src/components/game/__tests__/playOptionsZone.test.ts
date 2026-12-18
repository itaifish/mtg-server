import { describe, expect, it } from 'vitest';
import { LegalActionType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction } from '@/types/models';
import { playOptions } from '../playOptions';
import { IN_GAME, ME, OPPONENT } from './gameA11yFixtures';

const SHOCK = 41;
const OPPONENT_BOLT = 42;
const SUSPENDED = 43;

const state = {
  ...IN_GAME,
  graveyards: [
    ...(IN_GAME.graveyards ?? []),
    { playerId: OPPONENT, cards: [{ objectId: OPPONENT_BOLT, name: 'Lightning Bolt', oracleId: 'oracle-opp', cardTypes: ['Instant'], manaCost: ['{R}'], manaValue: 1 }] },
  ],
  exile: [{ objectId: SUSPENDED, name: 'Lotus Bloom', oracleId: 'oracle-lotus', cardTypes: ['Artifact'], manaValue: 0 }],
} satisfies GetGameStateResponse;

const casts: LegalAction[] = [
  { actionType: LegalActionType.CAST_SPELL, objectId: SHOCK, manaCost: ['{R}'] },
  { actionType: LegalActionType.CAST_SPELL, objectId: OPPONENT_BOLT, manaCost: ['{R}'] },
  { actionType: LegalActionType.CAST_SPELL, objectId: SUSPENDED, manaCost: [] },
  { actionType: LegalActionType.PLAY_LAND, objectId: 11 },
];

function labels(): string[] {
  return playOptions(state, casts, ME).map((option) => option.label);
}

describe('playOptions for cards played from outside the hand', () => {
  it('marks a card in the player\'s graveyard', () => {
    expect(labels()).toContain('Cast Shock from your graveyard');
  });

  it('says "a graveyard" for a card in the opponent\'s graveyard', () => {
    expect(labels()).toContain('Cast Lightning Bolt from a graveyard');
  });

  it('marks a card in exile', () => {
    expect(labels()).toContain('Cast Lotus Bloom from exile');
  });

  it('does not add a zone to a play action', () => {
    expect(labels()).not.toContain('Play Mountain from your graveyard');
    expect(labels()).toContain('Play Mountain');
  });
});
