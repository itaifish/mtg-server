import type { SpellTarget } from '@/types/actions';
import type { GetGameStateResponse } from '@/types/api';
import type { TargetingMode } from '@/stores/uiStore';
import type { TargetCost } from '@/types/models';
import { canChooseTarget, isSameTarget } from '@/utils/targetLegality';

const TAPPED_DETAIL = 'tapped';
const UNTAPPED_DETAIL = 'untapped';

export { isSameTarget };

export function isTargetSelected(selected: SpellTarget[], target: SpellTarget): boolean {
  return selected.some((candidate) => isSameTarget(candidate, target));
}

/**
 * CR 601.2f: what the spell costs with the chosen targets. The first entry
 * of `targetCosts` that has a chosen target gives the cost. `manaCost` is
 * the cost when no entry has one.
 */
export function costForTargets(
  manaCost: string[],
  targetCosts: readonly TargetCost[],
  chosen: SpellTarget[],
): string[] {
  const match = targetCosts.find((cost) => cost.targets.some((target) => isTargetSelected(chosen, target)));
  return match?.manaCost ?? manaCost;
}

/**
 * Whether a click on `target` chooses it now. False outside a targeting
 * step, for a chosen target, and for a target the server does not list.
 */
export function isOpenTarget(targetingMode: TargetingMode | null, target: SpellTarget): boolean {
  return targetingMode !== null
    && !isTargetSelected(targetingMode.selectedTargets, target)
    && canChooseTarget(targetingMode, target);
}

/** Whether the targeting step has the server's legal targets, so the table can show them. */
export function showsLegalTargets(targetingMode: TargetingMode | null): boolean {
  return targetingMode?.legalTargets !== undefined;
}

export function toggleTarget(
  targetingMode: TargetingMode | null,
  target: SpellTarget,
  addTarget: (target: SpellTarget) => void,
  removeTarget: (target: SpellTarget) => void,
): void {
  if (!targetingMode) return;
  if (isTargetSelected(targetingMode.selectedTargets, target)) {
    removeTarget(target);
  } else if (canChooseTarget(targetingMode, target)) {
    addTarget(target);
  }
}

export function targetLabel(target: SpellTarget, gameState: GetGameStateResponse | null): string {
  if (!gameState) return 'target';

  if ('player' in target) {
    const player = gameState.players.find((candidate) => candidate.playerId === target.player.playerId);
    return player?.name ?? 'Player';
  }

  const objectId = target.object.objectId;
  const permanent = gameState.battlefield?.find((candidate) => candidate.objectId === objectId);
  if (permanent) {
    const namesakes = (gameState.battlefield ?? []).filter((other) => other.name === permanent.name
      && other.objectId !== permanent.objectId);
    const details: string[] = [];
    if (namesakes.some((other) => other.controller !== permanent.controller)) {
      const controller = gameState.players.find((candidate) => candidate.playerId === permanent.controller);
      if (controller) details.push(controller.name);
    }
    if (namesakes.some((other) => other.tapped !== permanent.tapped)) {
      details.push(permanent.tapped ? TAPPED_DETAIL : UNTAPPED_DETAIL);
    }
    return details.length > 0 ? `${permanent.name} (${details.join(', ')})` : permanent.name;
  }

  const handCard = gameState.hand?.find((candidate) => candidate.objectId === objectId);
  if (handCard) return handCard.name;

  const stackEntry = gameState.stack?.find((candidate) => candidate.objectId === objectId);
  if (stackEntry) return stackEntry.name;

  const zoneCard = [...(gameState.exile ?? []), ...(gameState.graveyards ?? []).flatMap((zone) => zone.cards)]
    .find((candidate) => candidate.objectId === objectId);
  return zoneCard?.name ?? `Object #${objectId}`;
}