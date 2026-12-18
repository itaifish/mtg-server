import type { LegalAction, SpellTarget } from '@mtg-server/client';

import { planCast } from './cast-plan';
import type { TargetedPermanent } from './greedy-targets';
import { emptyCounts, type ManaCounts, type ManaSource } from './mana-plan';

const ME = 'alice';
const OPPONENT = 'bob';
const SPELL = 1;
const MY_TREASURE = 11;
const MY_MOUNTAIN = 12;
const THEIR_TREASURE = 21;
const THEIR_SECOND_TREASURE = 22;

const BATTLEFIELD: TargetedPermanent[] = [
	{ objectId: MY_TREASURE, controller: ME },
	{ objectId: MY_MOUNTAIN, controller: ME },
	{ objectId: THEIR_TREASURE, controller: OPPONENT },
	{ objectId: THEIR_SECOND_TREASURE, controller: OPPONENT },
];

function object(objectId: number): SpellTarget {
	return { object: { objectId } };
}

function red(amount: number): ManaCounts {
	return { ...emptyCounts(), RED: amount };
}

function redSource(objectId: number): ManaSource {
	return { objectId, abilityIndex: 0, produced: red(1) };
}

/** A spell that costs {R} and targets one artifact from each list. */
function shatter(...legalTargets: SpellTarget[][]): LegalAction {
	return {
		actionType: 'CAST_SPELL',
		objectId: SPELL,
		manaCost: ['{R}'],
		targetRequirements: legalTargets.map((targets) => ({
			validKinds: ['ARTIFACT'],
			legalTargets: targets,
		})),
	};
}

describe('planCast', () => {
	it('keeps the first choice when another permanent pays', () => {
		const spell = shatter([object(MY_TREASURE)]);

		const cast = planCast(spell, OPPONENT, BATTLEFIELD, red(0), [redSource(MY_MOUNTAIN)]);

		expect(cast?.targets).toEqual([object(MY_TREASURE)]);
		expect(cast?.plan.taps.map((tap) => tap.objectId)).toEqual([MY_MOUNTAIN]);
	});

	it('keeps the first choice when the pool pays and nothing is tapped', () => {
		const spell = shatter([object(MY_TREASURE)]);

		const cast = planCast(spell, OPPONENT, BATTLEFIELD, red(1), [redSource(MY_TREASURE)]);

		expect(cast?.targets).toEqual([object(MY_TREASURE)]);
		expect(cast?.plan.taps).toEqual([]);
	});

	it('takes the next listed target when the first choice pays for the spell', () => {
		const spell = shatter([object(MY_TREASURE), object(MY_MOUNTAIN)]);

		const cast = planCast(spell, OPPONENT, BATTLEFIELD, red(0), [redSource(MY_TREASURE)]);

		expect(cast?.targets).toEqual([object(MY_MOUNTAIN)]);
		expect(cast?.plan.taps.map((tap) => tap.objectId)).toEqual([MY_TREASURE]);
	});

	it('gives up when the only listed target pays for the spell', () => {
		const spell = shatter([object(MY_TREASURE)]);

		expect(
			planCast(spell, OPPONENT, BATTLEFIELD, red(0), [redSource(MY_TREASURE)]),
		).toBeUndefined();
	});

	it('checks every target of the spell against the payment', () => {
		const spell = shatter(
			[object(THEIR_TREASURE)],
			[object(MY_TREASURE), object(THEIR_SECOND_TREASURE)],
		);

		const cast = planCast(spell, OPPONENT, BATTLEFIELD, red(0), [redSource(MY_TREASURE)]);

		expect(cast?.targets).toEqual([object(THEIR_TREASURE), object(THEIR_SECOND_TREASURE)]);
	});

	// The cost changes with the targets (CR 601.2f), so leaving a target out
	// can change which permanents pay.
	it('plans the payment again for the cost of the new targets', () => {
		const spell: LegalAction = {
			...shatter([object(MY_TREASURE), object(THEIR_TREASURE)]),
			manaCost: ['{1}', '{R}'],
			targetCosts: [{ targets: [object(MY_TREASURE)], manaCost: ['{R}'] }],
		};
		const battlefield: TargetedPermanent[] = [{ objectId: MY_TREASURE, controller: OPPONENT }];
		const sources = [redSource(MY_TREASURE), redSource(MY_MOUNTAIN)];

		const cast = planCast(spell, OPPONENT, battlefield, red(0), sources);

		expect(cast?.targets).toEqual([object(THEIR_TREASURE)]);
		expect(cast?.plan.taps.map((tap) => tap.objectId)).toEqual([MY_TREASURE, MY_MOUNTAIN]);
		expect(cast?.plan.payment).toEqual([['RED'], ['RED']]);
	});

	it('gives up when the mana is short', () => {
		const spell = shatter([object(THEIR_TREASURE)]);

		expect(planCast(spell, OPPONENT, BATTLEFIELD, red(0), [])).toBeUndefined();
	});

	it('plans a spell without targets', () => {
		const spell: LegalAction = { actionType: 'CAST_SPELL', objectId: SPELL, manaCost: ['{R}'] };

		const cast = planCast(spell, OPPONENT, BATTLEFIELD, red(0), [redSource(MY_MOUNTAIN)]);

		expect(cast?.targets).toEqual([]);
		expect(cast?.plan.taps.map((tap) => tap.objectId)).toEqual([MY_MOUNTAIN]);
	});
});
