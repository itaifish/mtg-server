import type { PermanentInfo } from '@/types/api';
import type { AttackTargetInfo, PlayerInfo } from '@/types/models';

const PLAYER_KEY_PREFIX = 'player:';
const PLANESWALKER_KEY_PREFIX = 'planeswalker:';
const UNKNOWN_PLANESWALKER = 'Planeswalker';

export interface AttackTargetChoice {
  key: string;
  label: string;
  target: AttackTargetInfo;
}

function loyaltyNote(permanent: PermanentInfo | undefined): string {
  return permanent?.loyalty != null ? `, loyalty ${permanent.loyalty}` : '';
}

/**
 * CR 508.1b: what an attacker may attack, in the order the server lists it,
 * as "Bob" for the player and "Teferi, Time Raveler (Bob's planeswalker,
 * loyalty 4)" for a planeswalker.
 */
export function attackTargetChoices(
  attackTargets: readonly AttackTargetInfo[] | undefined,
  players: readonly PlayerInfo[],
  battlefield: readonly PermanentInfo[],
): AttackTargetChoice[] {
  return (attackTargets ?? []).map((target) => {
    const playerName = players.find((player) => player.playerId === target.playerId)?.name ?? target.playerId;
    if (target.planeswalkerId == null) {
      return { key: `${PLAYER_KEY_PREFIX}${target.playerId}`, label: playerName, target };
    }
    const permanent = battlefield.find((candidate) => candidate.objectId === target.planeswalkerId);
    return {
      key: `${PLANESWALKER_KEY_PREFIX}${target.planeswalkerId}`,
      label: `${permanent?.name ?? UNKNOWN_PLANESWALKER} (${playerName}'s planeswalker${loyaltyNote(permanent)})`,
      target,
    };
  });
}
