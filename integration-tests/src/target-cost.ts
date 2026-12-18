import type { LegalAction, SpellTarget } from '@mtg-server/client';

function isSameTarget(a: SpellTarget, b: SpellTarget): boolean {
	if (a.player && b.player) return a.player.playerId === b.player.playerId;
	if (a.object && b.object) return a.object.objectId === b.object.objectId;
	return false;
}

/**
 * CR 601.2f: what the spell costs with the chosen targets. The first entry
 * of the action's `targetCosts` that has a chosen target gives the cost.
 * `manaCost` is the cost when no entry has one.
 */
export function costForTargets(action: LegalAction, chosen: SpellTarget[]): string[] {
	const match = (action.targetCosts ?? []).find((cost) =>
		(cost.targets ?? []).some((target) =>
			chosen.some((candidate) => isSameTarget(candidate, target)),
		),
	);
	return match?.manaCost ?? action.manaCost ?? [];
}
