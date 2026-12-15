import type { ManaPoolInfo } from '@mtg-server/client';

import {
	emptyCounts,
	planPayment,
	unrestrictedCounts,
	type ManaCounts,
	type ManaSource,
} from './mana-plan';

const MOUNTAIN = 1;
const FOUNDRY = 2;
const TOWER = 3;
const TOWER_MANA = 3;
const RED_ABILITY = 0;
const WHITE_ABILITY = 1;

function counts(partial: Partial<ManaCounts>): ManaCounts {
	return { ...emptyCounts(), ...partial };
}

function source(objectId: number, abilityIndex: number, produced: Partial<ManaCounts>): ManaSource {
	return { objectId, abilityIndex, produced: counts(produced) };
}

const SOURCES = [
	source(MOUNTAIN, RED_ABILITY, { RED: 1 }),
	source(FOUNDRY, RED_ABILITY, { RED: 1 }),
	source(FOUNDRY, WHITE_ABILITY, { WHITE: 1 }),
	source(TOWER, RED_ABILITY, { COLORLESS: TOWER_MANA }),
];

describe('planPayment', () => {
	it('taps the ability that makes the color a symbol needs', () => {
		const plan = planPayment(['{W}'], emptyCounts(), SOURCES);
		expect(plan?.taps).toEqual([SOURCES[2]]);
		expect(plan?.payment).toEqual([['WHITE']]);
	});

	it('pays colored symbols before generic ones and uses each object once', () => {
		const plan = planPayment(['{1}', '{R}', '{W}'], emptyCounts(), SOURCES);
		expect(plan?.taps.map((tap) => tap.objectId)).toEqual([MOUNTAIN, FOUNDRY, TOWER]);
		expect(plan?.payment).toEqual([['COLORLESS'], ['RED'], ['WHITE']]);
	});

	it('pays from the pool before tapping', () => {
		const plan = planPayment(['{2}'], counts({ COLORLESS: 2 }), SOURCES);
		expect(plan).toEqual({ taps: [], payment: [['COLORLESS', 'COLORLESS']] });
	});

	it('gives up when the mana is short', () => {
		expect(planPayment(['{W}', '{W}'], emptyCounts(), SOURCES)).toBeUndefined();
	});

	it('gives up on symbols it does not pay', () => {
		expect(planPayment(['{X}', '{R}'], emptyCounts(), SOURCES)).toBeUndefined();
		expect(planPayment(['{R/W}'], emptyCounts(), SOURCES)).toBeUndefined();
	});
});

describe('pool counts', () => {
	const slot = (unrestricted: number) => ({ unrestricted, restricted: [] });
	const pool: ManaPoolInfo = {
		white: slot(1),
		blue: slot(0),
		black: slot(0),
		red: slot(0),
		green: slot(0),
		colorless: { unrestricted: 0, restricted: [{ amount: 2, restriction: 'Eldrazi' }] },
	};

	it('counts only unrestricted mana', () => {
		expect(unrestrictedCounts(pool)).toEqual(counts({ WHITE: 1 }));
	});
});
