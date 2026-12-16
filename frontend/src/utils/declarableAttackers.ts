import type { PermanentInfo } from '@/types/api';
import { canAttackNow } from './idleAutoPass';

const CREATURE_TYPE = 'creature';

/**
 * CR 508.1a: the creatures the player can declare as attackers. `listed` is
 * the server's list, which leaves out a creature with defender or under an
 * effect that stops it from attacking. Without it (an older server) the
 * untapped creatures that are not summoning sick stand in, and the server
 * can refuse one of them.
 */
export function declarableAttackers(
  battlefield: readonly PermanentInfo[],
  playerId: string,
  listed: readonly number[] | undefined,
): PermanentInfo[] {
  if (listed !== undefined) {
    const ids = new Set(listed);
    return battlefield.filter((permanent) => ids.has(permanent.objectId));
  }
  return battlefield.filter((permanent) => permanent.controller === playerId
    && permanent.cardTypes.some((cardType) => cardType.toLowerCase() === CREATURE_TYPE)
    && !permanent.tapped
    && canAttackNow(permanent));
}
