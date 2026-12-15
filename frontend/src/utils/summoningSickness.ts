import type { PermanentInfo } from '@/types/api';

const CREATURE_TYPE = 'Creature';

/** CR 302.6: only a creature is held back by entering this turn, so a land never shows the badge. */
export function showsSummoningSickness(permanent: Pick<PermanentInfo, 'summoningSick' | 'cardTypes'>): boolean {
  return permanent.summoningSick && (permanent.cardTypes ?? []).includes(CREATURE_TYPE);
}
