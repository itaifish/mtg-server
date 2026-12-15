import type { ChooseObjectsDecision, SpellTarget } from '@mtg-server/client';

import { defaultAnswer } from './decision-answers';

const FIRST_ID = 11;
const SECOND_ID = 12;
const THIRD_ID = 13;
const DAMAGE = 5;
const DISCARD_COUNT = 2;
const MIN_X = 1;
const MAX_X = 4;
const MIN_MODES = 2;

function object(objectId: number): SpellTarget {
	return { object: { objectId } };
}

function chooseObjects(min: number, allowRepeats: boolean): ChooseObjectsDecision {
	return {
		min,
		max: min,
		legalTargets: [object(FIRST_ID), object(SECOND_ID), object(THIRD_ID)],
		cards: [],
		revealHidden: false,
		allowRepeats,
	};
}

describe('defaultAnswer', () => {
	it('discards the first cards offered', () => {
		expect(defaultAnswer({ chooseObjects: chooseObjects(DISCARD_COUNT, false) })).toEqual({
			chooseObjects: { targets: [object(FIRST_ID), object(SECOND_ID)] },
		});
	});

	it('assigns every point of divided damage to the first blocker', () => {
		const answer = defaultAnswer({ chooseObjects: chooseObjects(DAMAGE, true) });
		expect(answer.chooseObjects?.targets).toEqual(
			Array.from({ length: DAMAGE }, () => object(FIRST_ID)),
		);
	});

	it('declines a yes/no question', () => {
		expect(defaultAnswer({ yesNo: {} })).toEqual({ yesNo: { value: false } });
	});

	it('picks the smallest number', () => {
		expect(defaultAnswer({ chooseNumber: { min: MIN_X, max: MAX_X } })).toEqual({
			chooseNumber: { value: MIN_X },
		});
	});

	it('picks the first modes up to the minimum', () => {
		const options = [{ label: 'a' }, { label: 'b' }, { label: 'c' }];
		expect(defaultAnswer({ chooseMode: { min: MIN_MODES, max: options.length, options } })).toEqual(
			{ chooseMode: { indices: [0, 1] } },
		);
	});

	it('keeps the offered order', () => {
		const objectIds = [THIRD_ID, FIRST_ID];
		expect(defaultAnswer({ orderObjects: { objectIds, cards: [] } })).toEqual({
			orderObjects: { objectIds },
		});
	});

	it('refuses a decision kind it does not know', () => {
		expect(() => defaultAnswer({ $unknown: ['newKind', {}] })).toThrow(/no default answer/);
	});
});
