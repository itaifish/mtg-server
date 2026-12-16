import type { SpellTarget } from '@/types/actions';
import type { GetGameStateResponse } from '@/types/api';
import type { TargetingMode } from '@/stores/uiStore';
import type { TargetCost } from '@/types/models';

export function isSameTarget(a: SpellTarget, b: SpellTarget): boolean {
  if ('player' in a && 'player' in b) return a.player.playerId === b.player.playerId;
  if ('object' in a && 'object' in b) return a.object.objectId === b.object.objectId;
  return false;
}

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

export function toggleTarget(
  targetingMode: TargetingMode | null,
  target: SpellTarget,
  addTarget: (target: SpellTarget) => void,
  removeTarget: (target: SpellTarget) => void,
): void {
  if (!targetingMode) return;
  if (isTargetSelected(targetingMode.selectedTargets, target)) {
    removeTarget(target);
  } else {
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
  if (permanent) return permanent.name;

  const handCard = gameState.hand?.find((candidate) => candidate.objectId === objectId);
  if (handCard) return handCard.name;

  const stackEntry = gameState.stack?.find((candidate) => candidate.objectId === objectId);
  if (stackEntry) return stackEntry.name;

  const zoneCard = [...(gameState.exile ?? []), ...(gameState.graveyards ?? []).flatMap((zone) => zone.cards)]
    .find((candidate) => candidate.objectId === objectId);
  return zoneCard?.name ?? `Object #${objectId}`;
}