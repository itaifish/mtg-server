import type { SpellTarget } from '@/types/actions';
import type { GetGameStateResponse } from '@/types/api';
import type { PlayerInfo, TargetRelation } from '@/types/models';
import { relatedTargets } from '@/utils/targetLegality';
import { targetLabel } from './targeting';

const FIRST_TARGET_NUMBER = 1;
const NO_RELATED_TARGET = 'There is no such target now.';

function controllerIdOf(target: SpellTarget, gameState: GetGameStateResponse): string | undefined {
  if ('player' in target) return target.player.playerId;
  return gameState.battlefield?.find((permanent) => permanent.objectId === target.object.objectId)?.controller;
}

function controllerOfAll(
  earlier: SpellTarget,
  related: readonly SpellTarget[],
  gameState: GetGameStateResponse,
): PlayerInfo | undefined {
  const controllerId = controllerIdOf(earlier, gameState);
  const controller = gameState.players.find((player) => player.playerId === controllerId);
  const hasAll = related.every((target) => 'object' in target && controllerIdOf(target, gameState) === controllerId);
  return hasAll ? controller : undefined;
}

/**
 * CR 115.1, 601.2c: why the target in place `slot` has only some of its
 * choices, once the earlier target that restricts it is in `chosen`. "Target
 * creature that player controls" takes a creature of the chosen player, or
 * of the controller of the chosen planeswalker.
 */
export function targetRelationHint(
  relation: TargetRelation | undefined,
  chosen: readonly SpellTarget[],
  slot: number,
  gameState: GetGameStateResponse | null,
  viewerId?: string | null,
): string | undefined {
  const related = relatedTargets(relation, chosen);
  if (relation === undefined || related === undefined || !gameState) return undefined;
  const earlier = chosen[relation.ofTarget];
  const earlierLabel = targetLabel(earlier, gameState);
  const earlierNumber = relation.ofTarget + FIRST_TARGET_NUMBER;
  const laterNumber = slot + FIRST_TARGET_NUMBER;
  const controller = controllerOfAll(earlier, related, gameState);
  let rule = `Target ${laterNumber} depends on target ${earlierNumber}. Only the targets that go with ${earlierLabel} are listed.`;
  if (controller && controller.playerId === viewerId) {
    const reason = 'player' in earlier ? 'you chose yourself for' : `you control ${earlierLabel},`;
    rule = `Target ${laterNumber} must be controlled by you, because ${reason} target ${earlierNumber}.`;
  } else if (controller && 'player' in earlier) {
    rule = `Target ${laterNumber} must be controlled by ${controller.name}, the player you chose for target ${earlierNumber}.`;
  } else if (controller) {
    rule = `Target ${laterNumber} must be controlled by ${controller.name}, who controls ${earlierLabel}, your target ${earlierNumber}.`;
  }
  return related.length === 0 ? `${rule} ${NO_RELATED_TARGET}` : rule;
}
