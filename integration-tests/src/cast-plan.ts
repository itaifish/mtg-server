import type { LegalAction, SpellTarget } from '@mtg-server/client';

import { chooseTargets, type TargetedPermanent } from './greedy-targets';
import { planPayment, type ManaCounts, type ManaPlan, type ManaSource } from './mana-plan';
import { costForTargets } from './target-cost';

/** The targets of a cast and the mana abilities that pay for it. */
export interface CastPlan {
	targets: SpellTarget[];
	plan: ManaPlan;
}

function paidWith(plan: ManaPlan): Set<number> {
	return new Set(plan.taps.map((source) => source.objectId));
}

/**
 * Chooses targets and a payment that do not use the same permanent. The
 * driver activates the planned mana abilities and then casts. A mana
 * ability taps or sacrifices its permanent, and the server can then refuse
 * that permanent as a target (a sacrificed Treasure, or a creature that
 * had to be untapped). The targets set the cost (CR 601.2f) and the cost
 * sets the payment, so each round keeps the permanents of the last payment
 * out of the targets and plans again. Undefined when the server lists no
 * other target or the mana is short.
 */
export function planCast(
	spell: LegalAction,
	opponent: string,
	battlefield: TargetedPermanent[],
	pool: ManaCounts,
	sources: ManaSource[],
): CastPlan | undefined {
	const excluded = new Set<number>();
	for (;;) {
		const targets = chooseTargets(spell, opponent, battlefield, excluded);
		const plan = targets && planPayment(costForTargets(spell, targets), pool, sources);
		if (!targets || !plan) return undefined;
		const payers = paidWith(plan);
		const clashes = targets
			.map((target) => target.object?.objectId)
			.filter((objectId) => objectId !== undefined && payers.has(objectId));
		if (clashes.length === 0) return { targets, plan };
		for (const objectId of clashes) excluded.add(objectId!);
	}
}
