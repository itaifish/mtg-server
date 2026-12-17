import type { PermanentInfo } from '@/types/api';

const CONVOKE_LINE = /^Convoke\b/m;
const CREATURE = 'Creature';

/** CR 702.51a: whether the card's text gives the spell convoke. */
export function hasConvoke(oracleText: string | undefined): boolean {
  return oracleText !== undefined && CONVOKE_LINE.test(oracleText);
}

/**
 * CR 702.51a: the untapped creatures the player can tap for convoke. Summoning
 * sickness does not matter, because convoke has no tap symbol.
 */
export function convokeCreatures(
  battlefield: readonly PermanentInfo[] | undefined,
  playerId: string | null,
): PermanentInfo[] {
  if (!playerId) return [];
  return (battlefield ?? []).filter((permanent) =>
    permanent.controller === playerId
    && !permanent.tapped
    && permanent.cardTypes.includes(CREATURE));
}