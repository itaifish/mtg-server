import { describe, expect, it } from 'vitest';
import { limitTargetsToX, smallestTargetX, targetManaValue, targetsLimitedByX } from '../xTargetLimit';
import { GameStatus, TargetKind } from '@/types/enums';
import type { CardInfo, GetGameStateResponse } from '@/types/api';
import type { TargetRequirement } from '@/types/models';

const TAMESHI_ABILITY =
  "{X}{W}, Return a land you control to its owner's hand: Return target artifact or enchantment card with mana value X or less from your graveyard to the battlefield";
const BELCHER_ID = 20;
const BAUBLE_ID = 21;
const UNKNOWN_ID = 99;
const BELCHER_MANA_VALUE = 4;
const BAUBLE_MANA_VALUE = 1;

function card(objectId: number, name: string, manaValue: number): CardInfo {
  return { objectId, name, oracleId: name, cardTypes: ['Artifact'], manaValue };
}

const STATE: GetGameStateResponse = {
  gameId: 'g1',
  status: GameStatus.IN_PROGRESS,
  players: [],
  turnNumber: 1,
  actionCount: 0,
  graveyards: [{ playerId: 'p1', cards: [card(BELCHER_ID, 'Goblin Charbelcher', BELCHER_MANA_VALUE), card(BAUBLE_ID, 'Bauble', BAUBLE_MANA_VALUE)] }],
};

function requirement(...objectIds: number[]): TargetRequirement {
  return { validKinds: [TargetKind.ARTIFACT], legalTargets: objectIds.map((objectId) => ({ object: { objectId } })) };
}

describe('targetsLimitedByX', () => {
  it('finds a target with mana value X or less', () => {
    expect(targetsLimitedByX(TAMESHI_ABILITY)).toBe(true);
    expect(targetsLimitedByX('Exile target creature with mana value X or less.')).toBe(true);
  });

  it('ignores a search, an X the text defines, and text with no X limit', () => {
    expect(targetsLimitedByX('Search your library for a green creature card with mana value X or less, put it onto the battlefield, then shuffle.')).toBe(false);
    expect(targetsLimitedByX("Put target creature card with mana value X or less onto the battlefield, where X is 2 plus the sacrificed creature's mana value.")).toBe(false);
    expect(targetsLimitedByX('{T}: Add {C}')).toBe(false);
    expect(targetsLimitedByX(undefined)).toBe(false);
  });
});

describe('targetManaValue', () => {
  it('reads the mana value of a card in a graveyard and nothing for a player or an unknown object', () => {
    expect(targetManaValue(STATE, { object: { objectId: BELCHER_ID } })).toBe(BELCHER_MANA_VALUE);
    expect(targetManaValue(STATE, { player: { playerId: 'p1' } })).toBeUndefined();
    expect(targetManaValue(STATE, { object: { objectId: UNKNOWN_ID } })).toBeUndefined();
  });
});

describe('limitTargetsToX', () => {
  it('keeps the targets with mana value X or less and those with no known mana value', () => {
    const [limited] = limitTargetsToX([requirement(BELCHER_ID, BAUBLE_ID, UNKNOWN_ID)], STATE, BAUBLE_MANA_VALUE);

    expect(limited.legalTargets).toEqual([{ object: { objectId: BAUBLE_ID } }, { object: { objectId: UNKNOWN_ID } }]);
  });

  it('leaves a requirement with no legal target list alone', () => {
    const open: TargetRequirement = { validKinds: [TargetKind.ARTIFACT] };

    expect(limitTargetsToX([open], STATE, 0)).toEqual([open]);
  });
});

describe('smallestTargetX', () => {
  it('is the smallest mana value among the legal targets', () => {
    expect(smallestTargetX([requirement(BELCHER_ID, BAUBLE_ID)], STATE)).toBe(BAUBLE_MANA_VALUE);
  });

  it('is undefined when a target has no known mana value or there are none', () => {
    expect(smallestTargetX([requirement(BELCHER_ID, UNKNOWN_ID)], STATE)).toBeUndefined();
    expect(smallestTargetX([requirement()], STATE)).toBeUndefined();
  });
});
