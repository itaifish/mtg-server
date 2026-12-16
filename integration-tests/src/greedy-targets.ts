import type { LegalAction, PermanentInfo, SpellTarget } from '@mtg-server/client';

/// What the driver reads of a permanent to choose a target.
export type TargetedPermanent = Pick<PermanentInfo, 'objectId' | 'controller'>;

/// The targets that hurt the opponent come first: the opponent, then a
/// permanent the opponent controls, then every other target.
const OPPONENT_RANK = 0;
const OPPONENT_PERMANENT_RANK = 1;
const OTHER_RANK = 2;

function rank(target: SpellTarget, opponent: string, battlefield: TargetedPermanent[]): number {
	if (target.player) {
		return target.player.playerId === opponent ? OPPONENT_RANK : OTHER_RANK;
	}
	const permanent = battlefield.find((card) => card.objectId === target.object?.objectId);
	return permanent?.controller === opponent ? OPPONENT_PERMANENT_RANK : OTHER_RANK;
}

const NO_OBJECTS: ReadonlySet<number> = new Set();

/// One target for each target of the action. Each one comes from the
/// targets the server lists as legal for it (`legalTargets`), so the server
/// accepts it. The choice is the first listed target of the lowest rank
/// that is not an object in `excluded`. Undefined when no listed target is
/// left for one of them.
export function chooseTargets(
	action: LegalAction,
	opponent: string,
	battlefield: TargetedPermanent[],
	excluded: ReadonlySet<number> = NO_OBJECTS,
): SpellTarget[] | undefined {
	const targets: SpellTarget[] = [];
	for (const requirement of action.targetRequirements ?? []) {
		const [first, ...others] = (requirement.legalTargets ?? []).filter(
			(target) => target.object?.objectId === undefined || !excluded.has(target.object.objectId),
		);
		if (!first) return undefined;
		const rankOf = (target: SpellTarget) => rank(target, opponent, battlefield);
		targets.push(
			others.reduce((best, target) => (rankOf(target) < rankOf(best) ? target : best), first),
		);
	}
	return targets;
}
