import type { LegalAction, ManaPoolInfo, ManaPoolSlotInfo } from '@mtg-server/client';

import { emptyCounts, manaSourcesIn } from './mana-plan';

const MOUNTAIN = 1;
const ANCIENT_TOWER = 2;
const LAND_IN_HAND = 3;
const GILDED_GOOSE = 4;
const TREASURE = 5;
const FIRST_ABILITY = 0;
const ELDRAZI_ONLY = { amount: 2, restriction: 'Eldrazi' };

function slot(unrestricted: number): ManaPoolSlotInfo {
	return { unrestricted, restricted: [] };
}

function pool(slots: Partial<ManaPoolInfo>): ManaPoolInfo {
	const empty = slot(0);
	return {
		white: empty,
		blue: empty,
		black: empty,
		red: empty,
		green: empty,
		colorless: empty,
		...slots,
	};
}

function manaAbility(objectId: number, manaProduced: ManaPoolInfo): LegalAction {
	return {
		actionType: 'ACTIVATE_MANA_ABILITY',
		objectId,
		abilityIndex: FIRST_ABILITY,
		manaProduced,
	};
}

describe('manaSourcesIn', () => {
	it('turns each mana ability into a source with the mana it makes', () => {
		expect(manaSourcesIn([manaAbility(MOUNTAIN, pool({ red: slot(1) }))])).toEqual([
			{
				objectId: MOUNTAIN,
				abilityIndex: FIRST_ABILITY,
				produced: { ...emptyCounts(), RED: 1 },
			},
		]);
	});

	it('leaves out actions that are not mana abilities', () => {
		const playLand: LegalAction = { actionType: 'PLAY_LAND', objectId: LAND_IN_HAND };
		expect(manaSourcesIn([playLand])).toEqual([]);
	});

	it('leaves out an ability that makes restricted mana', () => {
		const restricted = manaAbility(
			ANCIENT_TOWER,
			pool({ colorless: { unrestricted: 0, restricted: [ELDRAZI_ONLY] } }),
		);
		expect(manaSourcesIn([restricted])).toEqual([]);
	});

	it('leaves out an ability that sacrifices another permanent', () => {
		const goose: LegalAction = {
			...manaAbility(GILDED_GOOSE, pool({ green: slot(1) })),
			costs: [
				{ kind: 'TAP', description: '{T}' },
				{ kind: 'SACRIFICE', amount: 1, description: 'Sacrifice a Food' },
			],
		};
		const treasure: LegalAction = {
			...manaAbility(TREASURE, pool({ green: slot(1) })),
			costs: [
				{ kind: 'TAP', description: '{T}' },
				{ kind: 'SACRIFICE_SELF', description: 'Sacrifice this permanent' },
			],
		};
		const sources = manaSourcesIn([goose, treasure]);
		expect(sources.map((source) => source.objectId)).toEqual([TREASURE]);
	});

	it('leaves out an ability that makes no mana', () => {
		expect(manaSourcesIn([manaAbility(MOUNTAIN, pool({}))])).toEqual([]);
	});
});
